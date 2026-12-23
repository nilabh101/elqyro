use crate::models::{NetworkInterface, NetworkInterfaceThroughput, NetworkThroughput};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

#[derive(Clone, Copy)]
struct CounterSample {
    received_bytes: u64,
    transmitted_bytes: u64,
    sampled_at: Instant,
}

static PREVIOUS_COUNTERS: OnceLock<Mutex<HashMap<String, CounterSample>>> = OnceLock::new();

pub fn calculate(interfaces: &[NetworkInterface]) -> Result<NetworkThroughput, String> {
    let tracker = PREVIOUS_COUNTERS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut previous = tracker
        .lock()
        .map_err(|error| format!("Network counter lock was poisoned: {error}"))?;
    Ok(CounterRateTracker::sample(
        &mut previous,
        interfaces,
        Instant::now(),
    ))
}

struct CounterRateTracker;

impl CounterRateTracker {
    fn sample(
        previous: &mut HashMap<String, CounterSample>,
        interfaces: &[NetworkInterface],
        now: Instant,
    ) -> NetworkThroughput {
        let mut next = HashMap::new();
        let mut rates = Vec::with_capacity(interfaces.len());
        let mut total_download = 0.0;
        let mut total_upload = 0.0;
        let mut all_downloads_available = !interfaces.is_empty();
        let mut all_uploads_available = !interfaces.is_empty();

        for interface in interfaces {
            let prior = previous.get(&interface.name);
            let elapsed = prior.map(|sample| now.duration_since(sample.sampled_at).as_secs_f64());
            let download = prior.zip(elapsed).and_then(|(sample, seconds)| {
                (seconds > 0.0 && interface.received_bytes >= sample.received_bytes)
                    .then(|| (interface.received_bytes - sample.received_bytes) as f64 / seconds)
            });
            let upload = prior.zip(elapsed).and_then(|(sample, seconds)| {
                (seconds > 0.0 && interface.transmitted_bytes >= sample.transmitted_bytes).then(
                    || (interface.transmitted_bytes - sample.transmitted_bytes) as f64 / seconds,
                )
            });
            if let Some(value) = download {
                total_download += value;
            } else {
                all_downloads_available = false;
            }
            if let Some(value) = upload {
                total_upload += value;
            } else {
                all_uploads_available = false;
            }
            rates.push(NetworkInterfaceThroughput {
                name: interface.name.clone(),
                download_bytes_per_second: download,
                upload_bytes_per_second: upload,
                traffic_observed: download.is_some_and(|value| value > 0.0)
                    || upload.is_some_and(|value| value > 0.0),
            });
            next.insert(
                interface.name.clone(),
                CounterSample {
                    received_bytes: interface.received_bytes,
                    transmitted_bytes: interface.transmitted_bytes,
                    sampled_at: now,
                },
            );
        }

        *previous = next;
        NetworkThroughput {
            download_bytes_per_second: all_downloads_available.then_some(total_download),
            upload_bytes_per_second: all_uploads_available.then_some(total_upload),
            interfaces: rates,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CounterRateTracker, CounterSample};
    use crate::models::NetworkInterface;
    use std::collections::HashMap;
    use std::time::{Duration, Instant};

    fn interface(received: u64, transmitted: u64) -> NetworkInterface {
        NetworkInterface {
            name: "Wi-Fi".to_owned(),
            received_bytes: received,
            transmitted_bytes: transmitted,
        }
    }

    #[test]
    fn throughput_requires_two_monotonic_os_counter_samples() {
        let start = Instant::now();
        let mut shared = HashMap::new();
        let first = CounterRateTracker::sample(&mut shared, &[interface(100, 200)], start);
        assert_eq!(first.download_bytes_per_second, None);

        let next = CounterRateTracker::sample(
            &mut shared,
            &[interface(1_100, 700)],
            start + Duration::from_secs(2),
        );
        assert_eq!(next.download_bytes_per_second, Some(500.0));
        assert_eq!(next.upload_bytes_per_second, Some(250.0));
        assert!(next.interfaces[0].traffic_observed);
    }

    #[test]
    fn reset_counters_are_unavailable_not_negative_rates() {
        let start = Instant::now();
        let mut shared = HashMap::from([(
            "Wi-Fi".to_owned(),
            CounterSample {
                received_bytes: 500,
                transmitted_bytes: 500,
                sampled_at: start,
            },
        )]);
        let result = CounterRateTracker::sample(
            &mut shared,
            &[interface(1, 2)],
            start + Duration::from_secs(1),
        );
        assert_eq!(result.download_bytes_per_second, None);
        assert_eq!(result.upload_bytes_per_second, None);
    }
}
