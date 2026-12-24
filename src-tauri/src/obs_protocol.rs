use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(3);

type ObsSocket = WebSocketStream<MaybeTlsStream<TcpStream>>;

pub struct ObsClient {
    socket: ObsSocket,
    next_request_id: u64,
    pub obs_version: String,
    pub websocket_version: String,
    meter_levels: HashMap<String, (Instant, Vec<f64>)>,
}

impl ObsClient {
    pub async fn connect(host: &str, port: u16, password: &str) -> Result<Self, String> {
        let host = host.trim_matches(['[', ']']);
        let authority = if host.contains(':') {
            format!("[{host}]:{port}")
        } else {
            format!("{host}:{port}")
        };
        let endpoint = format!("ws://{authority}");
        let (mut socket, _) = timeout(CONNECT_TIMEOUT, connect_async(endpoint))
            .await
            .map_err(|_| "Timed out connecting to OBS WebSocket.".to_owned())?
            .map_err(|error| format!("OBS WebSocket is unavailable: {error}"))?;

        let hello = read_json(&mut socket).await?;
        if hello.get("op").and_then(Value::as_u64) != Some(0) {
            return Err("OBS sent an invalid WebSocket handshake.".to_owned());
        }
        let data = hello
            .get("d")
            .ok_or_else(|| "OBS handshake did not include protocol details.".to_owned())?;
        let rpc_version = data
            .get("rpcVersion")
            .and_then(Value::as_u64)
            .ok_or_else(|| "OBS did not provide a supported protocol version.".to_owned())?;
        if rpc_version == 0 {
            return Err("OBS WebSocket protocol version is unsupported.".to_owned());
        }
        let authentication = data.get("authentication");
        let auth_value = match authentication {
            Some(authentication) => {
                let salt = authentication
                    .get("salt")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "OBS authentication challenge is invalid.".to_owned())?;
                let challenge = authentication
                    .get("challenge")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "OBS authentication challenge is invalid.".to_owned())?;
                Some(authentication_response(password, salt, challenge))
            }
            None => {
                return Err(
                    "OBS WebSocket authentication is disabled. Set a password in OBS before connecting."
                        .to_owned(),
                );
            }
        };
        let mut identify = json!({
            "rpcVersion": rpc_version.min(1),
            "eventSubscriptions": 1 << 16
        });
        if let Some(authentication) = auth_value {
            identify["authentication"] = Value::String(authentication);
        }
        socket
            .send(Message::Text(
                json!({"op": 1, "d": identify}).to_string().into(),
            ))
            .await
            .map_err(|_| "Could not identify with OBS WebSocket.".to_owned())?;

        let identified = read_json(&mut socket).await.map_err(|error| {
            format!("OBS WebSocket authentication or protocol negotiation failed: {error}")
        })?;
        if identified.get("op").and_then(Value::as_u64) != Some(2) {
            return Err(
                "OBS WebSocket authentication failed or the protocol was rejected.".to_owned(),
            );
        }
        let mut client = Self {
            socket,
            next_request_id: 1,
            obs_version: data
                .get("obsStudioVersion")
                .and_then(Value::as_str)
                .unwrap_or("Unknown")
                .to_owned(),
            websocket_version: data
                .get("obsWebSocketVersion")
                .and_then(Value::as_str)
                .unwrap_or("Unknown")
                .to_owned(),
            meter_levels: HashMap::new(),
        };
        let version = client.request("GetVersion", json!({})).await?;
        if let Some(value) = version.get("obsVersion").and_then(Value::as_str) {
            client.obs_version = value.to_owned();
        }
        if let Some(value) = version.get("obsWebSocketVersion").and_then(Value::as_str) {
            client.websocket_version = value.to_owned();
        }
        Ok(client)
    }

    pub fn meter_levels_for(&self, input_name: &str) -> Option<Vec<f64>> {
        self.meter_levels
            .get(input_name)
            .and_then(|(observed_at, levels)| {
                (observed_at.elapsed() <= Duration::from_secs(1)).then(|| levels.clone())
            })
    }

    pub async fn request(
        &mut self,
        request_type: &str,
        request_data: Value,
    ) -> Result<Value, String> {
        let request_id = format!("elqyro-{}", self.next_request_id);
        self.next_request_id = self.next_request_id.wrapping_add(1);
        self.socket
            .send(Message::Text(
                json!({
                    "op": 6,
                    "d": {
                        "requestType": request_type,
                        "requestId": request_id,
                        "requestData": request_data
                    }
                })
                .to_string()
                .into(),
            ))
            .await
            .map_err(|_| "OBS WebSocket connection was lost.".to_owned())?;

        timeout(REQUEST_TIMEOUT, async {
            loop {
                let message = self
                    .socket
                    .next()
                    .await
                    .ok_or_else(|| "OBS WebSocket connection was closed.".to_owned())?
                    .map_err(|_| "OBS WebSocket connection was lost.".to_owned())?;
                match message {
                    Message::Text(text) => {
                        let value: Value = serde_json::from_str(text.as_ref()).map_err(|_| {
                            "OBS returned an invalid WebSocket response.".to_owned()
                        })?;
                        if update_meter_levels(&value, &mut self.meter_levels) {
                            continue;
                        }
                        if value.get("op").and_then(Value::as_u64) == Some(7)
                            && value
                                .get("d")
                                .and_then(|data| data.get("requestId"))
                                .and_then(Value::as_str)
                                == Some(request_id.as_str())
                        {
                            return parse_request_response(&value, request_type, &request_id);
                        }
                    }
                    Message::Close(_) => {
                        return Err("OBS WebSocket connection was closed.".to_owned());
                    }
                    Message::Ping(payload) => {
                        self.socket
                            .send(Message::Pong(payload))
                            .await
                            .map_err(|_| "OBS WebSocket connection was lost.".to_owned())?;
                    }
                    _ => {}
                }
            }
        })
        .await
        .map_err(|_| format!("OBS request {request_type} timed out."))?
    }
}

fn update_meter_levels(message: &Value, meters: &mut HashMap<String, (Instant, Vec<f64>)>) -> bool {
    let Some(event) = message.get("d") else {
        return false;
    };
    if message.get("op").and_then(Value::as_u64) != Some(5)
        || event.get("eventType").and_then(Value::as_str) != Some("InputVolumeMeters")
    {
        return false;
    }
    if let Some(inputs) = event
        .get("eventData")
        .and_then(|data| data.get("inputs"))
        .and_then(Value::as_array)
    {
        for input in inputs {
            let Some(name) = input.get("inputName").and_then(Value::as_str) else {
                continue;
            };
            let Some(levels) = input.get("inputLevelsMul").and_then(Value::as_array) else {
                continue;
            };
            let values = levels
                .iter()
                .flat_map(|channel| channel.as_array().into_iter().flatten())
                .filter_map(Value::as_f64)
                .filter(|value| value.is_finite() && *value >= 0.0)
                .collect::<Vec<_>>();
            if !values.is_empty() {
                meters.insert(name.to_owned(), (Instant::now(), values));
            }
        }
    }
    true
}

async fn read_json(socket: &mut ObsSocket) -> Result<Value, String> {
    let message = timeout(REQUEST_TIMEOUT, socket.next())
        .await
        .map_err(|_| "Timed out waiting for the OBS WebSocket handshake.".to_owned())?
        .ok_or_else(|| "OBS WebSocket closed during the handshake.".to_owned())?
        .map_err(|_| "Could not read the OBS WebSocket handshake.".to_owned())?;
    let Message::Text(text) = message else {
        return Err("OBS WebSocket handshake was not a JSON text message.".to_owned());
    };
    serde_json::from_str(text.as_ref())
        .map_err(|_| "OBS sent an invalid WebSocket handshake.".to_owned())
}

fn authentication_response(password: &str, salt: &str, challenge: &str) -> String {
    let mut secret_input = password.as_bytes().to_vec();
    secret_input.extend_from_slice(salt.as_bytes());
    let secret = STANDARD.encode(Sha256::digest(secret_input));
    let mut response_input = secret.into_bytes();
    response_input.extend_from_slice(challenge.as_bytes());
    STANDARD.encode(Sha256::digest(response_input))
}

fn parse_request_response(
    response: &Value,
    expected_type: &str,
    expected_id: &str,
) -> Result<Value, String> {
    let data = response
        .get("d")
        .ok_or_else(|| "OBS returned an incomplete request response.".to_owned())?;
    if data.get("requestType").and_then(Value::as_str) != Some(expected_type) {
        return Err("OBS returned a response for a different request.".to_owned());
    }
    if data.get("requestId").and_then(Value::as_str) != Some(expected_id) {
        return Err("OBS returned a response with an invalid request identifier.".to_owned());
    }
    let status = data
        .get("requestStatus")
        .ok_or_else(|| "OBS response did not include a request status.".to_owned())?;
    if status.get("result").and_then(Value::as_bool) != Some(true) {
        let comment = status
            .get("comment")
            .and_then(Value::as_str)
            .unwrap_or("OBS rejected the request.");
        return Err(format!("{expected_type} failed: {comment}"));
    }
    Ok(data
        .get("responseData")
        .cloned()
        .unwrap_or_else(|| json!({})))
}

#[cfg(test)]
mod tests {
    use super::{ObsClient, authentication_response, parse_request_response, update_meter_levels};
    use futures_util::{SinkExt, StreamExt};
    use serde_json::json;
    use tokio::net::TcpListener;
    use tokio_tungstenite::accept_async;
    use tokio_tungstenite::tungstenite::Message;

    #[test]
    fn computes_the_official_obs_websocket_authentication_response() {
        assert_eq!(
            authentication_response(
                "supersecretpassword",
                "lM1GncleQOaCu9lT1yeUZhFYnqhsLLP1G5lAGo3ixaI=",
                "+IxH4CnCiqpX1rM9scsNynZzbOe4KhDeYcTNS3PDaeY="
            ),
            "1Ct943GAT+6YQUUX47Ia/ncufilbe6+oD6lY+5kaCu4="
        );
    }

    #[test]
    fn rejects_failed_or_malformed_obs_request_responses() {
        let failed = json!({
            "d": {
                "requestType": "StartStream",
                "requestId": "elqyro-1",
                "requestStatus": { "result": false, "comment": "No service configured" }
            }
        });
        assert!(
            parse_request_response(&failed, "StartStream", "elqyro-1")
                .expect_err("failed OBS result")
                .contains("No service configured")
        );

        let malformed = json!({"d": {"requestId": "wrong"}});
        assert!(parse_request_response(&malformed, "StartStream", "elqyro-1").is_err());
    }

    #[test]
    fn parses_only_real_obs_input_volume_meter_events() {
        let mut meters = std::collections::HashMap::new();
        let event = json!({
            "op": 5,
            "d": {
                "eventType": "InputVolumeMeters",
                "eventData": {
                    "inputs": [{
                        "inputName": "Microphone",
                        "inputLevelsMul": [[0.08, 0.11, 0.07], [0.02, 0.04, 0.01]]
                    }]
                }
            }
        });
        assert!(update_meter_levels(&event, &mut meters));
        assert_eq!(
            meters
                .get("Microphone")
                .map(|(_, levels)| levels.as_slice()),
            Some(&[0.08, 0.11, 0.07, 0.02, 0.04, 0.01][..])
        );
        assert!(!update_meter_levels(
            &json!({"op": 5, "d": {"eventType": "SceneChanged"}}),
            &mut meters
        ));
    }

    #[tokio::test]
    async fn authenticates_and_correlates_requests_with_a_mock_obs_server() {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("local test listener");
        let address = listener.local_addr().expect("listener address");
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.expect("test client");
            let mut socket = accept_async(stream).await.expect("websocket handshake");
            socket
                .send(Message::Text(
                    json!({
                        "op": 0,
                        "d": {
                            "obsStudioVersion": "31.0.0",
                            "obsWebSocketVersion": "5.5.0",
                            "rpcVersion": 1,
                            "authentication": {
                                "salt": "test-salt",
                                "challenge": "test-challenge"
                            }
                        }
                    })
                    .to_string()
                    .into(),
                ))
                .await
                .expect("send hello");
            let identify = socket
                .next()
                .await
                .expect("identify message")
                .expect("identify frame");
            let Message::Text(identify) = identify else {
                panic!("identify is text");
            };
            let identify: serde_json::Value =
                serde_json::from_str(identify.as_ref()).expect("identify JSON");
            assert_eq!(identify["op"], 1);
            assert_eq!(
                identify["d"]["authentication"],
                authentication_response("test-password", "test-salt", "test-challenge")
            );
            assert_eq!(identify["d"]["eventSubscriptions"], 1 << 16);
            socket
                .send(Message::Text(
                    json!({"op": 2, "d": {"negotiatedRpcVersion": 1}})
                        .to_string()
                        .into(),
                ))
                .await
                .expect("send identified");

            for _ in 0..2 {
                let request = socket
                    .next()
                    .await
                    .expect("request message")
                    .expect("request frame");
                let Message::Text(request) = request else {
                    panic!("request is text");
                };
                let request: serde_json::Value =
                    serde_json::from_str(request.as_ref()).expect("request JSON");
                let request_data = &request["d"];
                let response_data = if request_data["requestType"] == "GetVersion" {
                    json!({"obsVersion": "31.0.0", "obsWebSocketVersion": "5.5.0"})
                } else {
                    json!({"accepted": true})
                };
                socket
                    .send(Message::Text(
                        json!({
                            "op": 7,
                            "d": {
                                "requestType": request_data["requestType"],
                                "requestId": request_data["requestId"],
                                "requestStatus": {"result": true, "code": 100},
                                "responseData": response_data
                            }
                        })
                        .to_string()
                        .into(),
                    ))
                    .await
                    .expect("send request response");
            }
        });

        let mut client =
            ObsClient::connect(&address.ip().to_string(), address.port(), "test-password")
                .await
                .expect("authenticated connection");
        assert_eq!(client.obs_version, "31.0.0");
        assert_eq!(
            client
                .request("TestRequest", json!({}))
                .await
                .expect("correlated response")["accepted"],
            true
        );
        server.await.expect("mock server completes");
    }

    #[tokio::test]
    async fn reports_connection_refusal_without_claiming_connected() {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("temporary listener");
        let port = listener.local_addr().expect("listener address").port();
        drop(listener);
        match ObsClient::connect("127.0.0.1", port, "not-a-real-password").await {
            Err(error) => assert!(error.contains("unavailable")),
            Ok(_) => panic!("a closed listener cannot produce a connected OBS client"),
        }
    }
}
