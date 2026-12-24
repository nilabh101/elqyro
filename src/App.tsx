import { useCallback, useEffect, useRef, useState, type ReactNode } from 'react'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { open } from '@tauri-apps/plugin-dialog'
import { HardwareOverview } from './components/HardwareOverview'
import { GamePerformanceDashboard } from './components/GamePerformanceDashboard'
import { SmartModes } from './components/SmartModes'
import { StreamStudio } from './components/StreamStudio'
import { fetchPlatformInfo, isDesktopRuntime, type TelemetryState } from './systemInfo'
import {
  fetchGamingDashboard,
  fetchMonitoringConfig,
  saveMonitoringConfig,
  type GamingDashboardData,
  type GamingMonitorState,
  type MonitoringConfig,
} from './gamingMonitor'
import {
  addCustomApplication,
  addCustomGameDirectory,
  describeLibraryAvailability,
  getUserPreferences,
  installationStatusLabel,
  launchApplication,
  refreshApplications,
  refreshGames,
  saveUserPreferences,
  setLibraryFavorite,
  toDesktopAppEntry,
  toGameEntry,
  type DesktopAppEntry,
  type GameEntry,
  type UserPreferences,
} from './library'

const paths: Record<string, string> = {
  overview:'M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z',
  game:'M6 7h12c2 0 3 2 4 7s-2 5-4 3l-2-2H8l-2 2c-2 2-5 2-4-3s2-7 4-7ZM6 11h4m-2-2v4m7-2h.01m3 2h.01',
  apps:'m12 3 8 4.5v9L12 21l-8-4.5v-9L12 3Zm0 9 8-4.5M12 12 4 7.5m8 4.5v9',
  bolt:'m13 2-9 12h7l-1 8 10-12h-7l1-8Z',
  spark:'M12 2c.5 6 3.5 9 9 10-5.5 1-8.5 4-9 10-.5-6-3.5-9-9-10 5.5-1 8.5-4 9-10ZM20 2v4m-2-2h4',
  target:'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Zm0 5a4 4 0 1 0 0 8 4 4 0 0 0 0-8Zm0 4h.01',
  film:'M3 4h18v16H3zm4 0v16m10-16v16M3 9h4m-4 6h4m10-6h4m-4 6h4',
  chart:'M3 3v18h18M6 16l4-5 4 3 5-8',
  stream:'M3 5h18v13H3zM8 22h8m-4-4v4m-2-13 5 3-5 3z',
  record:'M5 6h10v12H5zM15 10l5-3v10l-5-3',
  audio:'M3 10v5h4l5 4V5L7 10H3Zm13-1a5 5 0 0 1 0 6m3-9a9 9 0 0 1 0 12',
  people:'M16 21v-2c0-2-2-3-4-3H8c-2 0-4 1-4 3v2m16 0v-2c0-2-1-3-3-3M10 5a4 4 0 1 0 0 8 4 4 0 0 0 0-8Zm6 0a4 4 0 0 1 0 8',
  award:'M8 3h8v7a4 4 0 0 1-8 0V3Zm0 2H4v2a4 4 0 0 0 4 4m8-6h4v2a4 4 0 0 1-4 4m-4 3v5m-4 2h8',
  clock:'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Zm0 4v5l3 2',
  link:'M10 13a4 4 0 0 0 6 0l4-4a4 4 0 0 0-6-6l-2 2m2 6a4 4 0 0 0-6 0l-4 4a4 4 0 0 0 6 6l2-2',
  settings:'M10 3h4l.7 3 2 .9 2.7-1.4 2 3.5-2.2 2v2l2.2 2-2 3.5-2.7-1.4-2 .9-.7 3h-4l-.7-3-2-.9-2.7 1.4-2-3.5 2.2-2v-2L2.6 9l2-3.5 2.7 1.4 2-.9L10 3Zm2 6a3 3 0 1 0 0 6 3 3 0 0 0 0-6Z',
  help:'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18ZM9 9a3 3 0 0 1 6 0c0 2-3 2-3 4m0 4h.01',
  search:'M10.5 4a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13Zm5 11 5 5',
  command:'M9 7a2 2 0 1 0-2 2h10a2 2 0 1 0-2-2v10a2 2 0 1 0 2-2H7a2 2 0 1 0 2 2Z',
  bell:'M18 8a6 6 0 0 0-12 0c0 7-3 7-3 9h18c0-2-3-2-3-9Zm-8 12a2 2 0 0 0 4 0',
  down:'m6 9 6 6 6-6', right:'m9 6 6 6-6 6', arrow:'M4 12h15m-6-6 6 6-6 6', back:'M20 12H5m6-6-6 6 6 6',
  calendar:'M4 6h16v15H4zM4 10h16M8 3v5m8-5v5',
  play:'m8 5 12 7-12 7z', plus:'M12 5v14M5 12h14', more:'M5 12h.01m7 0h.01m7 0h.01',
  cpu:'M6 6h12v12H6zM9 9h6v6H9zM9 3v3m6-3v3M9 18v3m6-3v3M3 9h3m-3 6h3m12-6h3m-3 6h3',
  gpu:'M3 6h18v12H3zm6 3a3 3 0 1 0 0 6 3 3 0 0 0 0-6Zm7 2h2m-2 3h2',
  ram:'M3 7h18v10H3zm4 4v2m5-2v2m5-2v2M6 17v3m6-3v3m6-3v3',
  disk:'M5 4h14l2 10v5H3v-5zm-2 10h18m-5 2.5h.01m2.5 0h.01',
  collapse:'M3 5h18v14H3zm6 0v14m7-10-3 3 3 3', check:'m5 12 4 4L19 6',
  star:'m12 3 2.8 5.7 6.2.9-4.5 4.4 1 6.2-5.5-3-5.5 3 1-6.2L3 9.6l6.2-.9L12 3Z',
  close:'m6 6 12 12M18 6 6 18', minus:'M5 12h14', max:'M5 5h14v14H5z', list:'M8 5h13M8 12h13M8 19h13M3 5h.01M3 12h.01M3 19h.01',
  refresh:'M20 7v5h-5M4 17v-5h5m-4-3a8 8 0 0 1 13-3l2 2M4 16l2 2a8 8 0 0 0 13-3',
  lock:'M5 10h14v11H5zm3 0V6a4 4 0 0 1 8 0v4', mail:'M3 5h18v14H3zm0 1 9 7 9-7',
  eye:'M2 12s4-6 10-6 10 6 10 6-4 6-10 6-10-6-10-6Zm10-2a2 2 0 1 0 0 4 2 2 0 0 0 0-4Z',
  note:'M9 18V5l11-2v13m-11 2c0 2-5 3-5 0s5-3 5 0Zm11-2c0 2-5 3-5 0s5-3 5 0Z',
  mic:'M9 5a3 3 0 0 1 6 0v7a3 3 0 0 1-6 0Zm-4 6v1a7 7 0 0 0 14 0v-1m-7 8v3',
  send:'m3 4 18 8-18 8 3-8-3-8Zm3 8h15', profile:'M4 21v-2a4 4 0 0 1 4-4h8a4 4 0 0 1 4 4v2M12 3a4 4 0 1 0 0 8 4 4 0 0 0 0-8Z',
  discord:'M7 7l2-1h6l2 1c2 2 3 5 3 8l-4 2-1-2m-6 0-1 2-4-2c0-3 1-6 3-8Zm2 5h.01m6 0h.01m-7 2c3 2 5 2 8 0',
  steam:'M12 3a9 9 0 1 1-8 13m0 0 4 2 3-3 5-3m-12 4 1-4 5 2m6-7a3 3 0 1 0 0 6 3 3 0 0 0 0-6Z',
  spotify:'M4 9c5-2 11-1 16 1M5 13c5-1 10-1 14 1M6 17c4-1 8-1 11 1',
  obs:'M12 3a5 5 0 0 1 5 5c0 1 0 2-1 3a5 5 0 1 1-5 8 5 5 0 1 1-4-8 5 5 0 0 1 5-8Z',
}

function Icon({ name, size = 18, className = '' }: { name: string; size?: number; className?: string }) {
  return <svg className={`shrink-0 ${className}`} width={size} height={size} viewBox="0 0 24 24" fill={name === 'play' ? 'currentColor' : 'none'} stroke="currentColor" strokeWidth={name === 'more' ? 3 : 1.65} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d={paths[name] ?? paths.apps}/></svg>
}
function Logo({ size = 33 }: { size?: number }) {
  return <svg width={size} height={size} viewBox="0 0 36 36" fill="none" aria-hidden="true" className="shrink-0"><path fill="#8875ff" d="M16 3 3 15v7l13-8z"/><path fill="#b8aaff" d="m20 3 13 12v7l-13-8z"/><path fill="#7060f5" d="m3 26 13-8v15z"/><path fill="#8875ff" d="m33 26-13-8v15z"/><path fill="#c7bdff" d="m18 15 4 4-4 4-4-4z"/></svg>
}

const groups = [
  ['Workspace', ['Overview','overview'], ['Game Library','game'], ['Applications','apps'], ['Smart Modes','bolt']],
  ['Intelligence', ['AI Assistant','spark']],
  ['Gaming', ['VALTRACKER','target'], ['Moments','film'], ['Game Performance','chart']],
  ['Creator Studio', ['Stream Studio','stream'], ['Recordings','record']],
  ['Entertainment', ['Audio Centre','audio'], ['Squad Hub','people']],
  ['Personal', ['Achievements','award'], ['Recap','clock'], ['Integrations','link']],
] as const
const allRoutes = groups.flatMap(group => group.slice(1).map(item => item as unknown as readonly [string,string]))
const future: Record<string,string[]> = {
  'AI Assistant':['Conversation history','Command approvals','Attachments & voice'],
  VALTRACKER:['Player overview','Rank progression','Match history','Agent statistics','Map performance','Win rate'],
  Moments:['Instant replay','Saved highlights','Clip timeline','Tags & editing','Export clips','AI suggestions'],
  Recordings:['Recording library','Capture profiles','Storage preferences'],
  'Audio Centre':['Input devices','Output devices','Device profiles','Audio diagnostics'],
  'Squad Hub':['Friends & groups','Invitations','Shared clips','Gaming sessions'],
  Achievements:['Gaming milestones','Personal records','Session history'],
  Recap:['Weekly statistics','Playtime trends','Session history'],
  Integrations:['Connected applications','Game integrations','Peripheral integrations','Plugin directory'],
}
type Game = GameEntry & { art?:string; logo?:string }
type DesktopApp = DesktopAppEntry
const pageClass = 'rounded-[14px] border border-line bg-panel'
const inputClass = 'min-h-11 w-full rounded-lg border border-line bg-base px-3 text-ink placeholder:text-dim focus-visible:outline-accent'
function Btn({children,onClick,primary=false,icon,type='button',disabled=false}: {children:ReactNode;onClick?:()=>void;primary?:boolean;icon?:string;type?:'button'|'submit';disabled?:boolean}) {
  return <button type={type} disabled={disabled} onClick={onClick} className={`inline-flex min-h-11 items-center justify-center gap-2 rounded-lg border px-3.5 font-semibold transition-colors disabled:opacity-55 ${primary?'border-transparent bg-accent text-[#100b24] hover:brightness-110':'border-line bg-raised text-ink hover:bg-card'}`}>{icon && <Icon name={icon} size={16}/>}{children}</button>
}
function IconBtn({icon,label,onClick,active=false,disabled=false}: {icon:string;label:string;onClick:()=>void;active?:boolean;disabled?:boolean}) {
  return <button type="button" disabled={disabled} title={label} aria-label={label} onClick={onClick} className={`grid size-11 shrink-0 place-items-center rounded-lg transition-colors hover:bg-raised hover:text-ink disabled:opacity-45 ${active?'bg-raised text-accent':'text-dim'}`}><Icon name={icon}/></button>
}
function Tag({children,color='accent'}:{children:ReactNode;color?:'accent'|'mint'|'dim'}) {
  return <span className={`inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded-md px-1.5 py-1 text-xs font-semibold leading-none ${color==='mint'?'bg-mint/10 text-mint':color==='dim'?'bg-raised text-dim':'bg-accent/12 text-accent'}`}>{children}</span>
}
function TileIcon({name,color,size=40}: {name:string;color:string;size?:number}) {
  return <span className="grid shrink-0 place-items-center rounded-[10px]" style={{width:size,height:size,color,background:`${color}20`}}><Icon name={name} size={size > 37 ? 20 : 17}/></span>
}
function Section({title,action,onClick,children}: {title:string;action?:string;onClick?:()=>void;children?:ReactNode}) {
  return <section className="min-w-0"><div className="mb-2 flex min-h-8 items-center justify-between gap-2"><h2 className="text-[17px] font-semibold tracking-[-.025em]">{title}</h2>{action && <button onClick={onClick} className="flex min-h-11 items-center gap-1.5 text-sm font-medium text-accent hover:text-ink">{action}<Icon name="arrow" size={15}/></button>}</div>{children}</section>
}
function Artwork({game,hero=false}: {game:Game;hero?:boolean}) {
  return <div className="pointer-events-none absolute inset-0 overflow-hidden bg-[#221b36]" aria-hidden="true">
    <div className="absolute inset-0 grid place-items-center text-accent/70"><Icon name="game" size={38}/></div>
    {game.art && <img src={`/art/${game.art}.webp`} alt="" className={`absolute inset-0 size-full object-cover transition-transform duration-300 group-hover:scale-[1.035] ${hero?'object-[62%_center]':'object-[67%_center]'}`} onError={e=>{e.currentTarget.hidden=true}}/>}
    {!hero && <div className="absolute inset-0 bg-gradient-to-t from-black/55 to-transparent"/>}
  </div>
}
function lastPlayed(day:number|null) { return day===null?'Never played':day===0?'Today':day===1?'Yesterday':`${day} days ago` }
function GameCard({game,onDetail,onLaunch,onFavourite,compact=false,list=false}: {game:Game;onDetail:()=>void;onLaunch:()=>void;onFavourite?:()=>void;compact?:boolean;list?:boolean}) {
  return <article className={`${pageClass} group relative overflow-hidden transition-colors hover:border-accent/55 ${list?'grid grid-cols-[100px_1fr]':''}`}>
    <button aria-label={`View ${game.name} details`} onClick={onDetail} className={`relative block w-full overflow-hidden text-left ${list?'h-full min-h-[84px]':compact?'h-[83px]':'h-[130px]'}`}><Artwork game={game}/>{compact && <span className="absolute bottom-2 left-2 rounded bg-black/65 px-1.5 text-xs font-bold leading-5">{game.logo ?? 'GAME'}</span>}</button>
    {onFavourite && !list && <div className="absolute right-1 top-1 rounded-lg bg-base/85"><IconBtn icon="star" label={game.favourite?`Remove ${game.name} from favourites`:`Favourite ${game.name}`} onClick={onFavourite} active={game.favourite}/></div>}
    <div className={`flex min-w-0 items-center justify-between gap-1 ${compact?'px-2.5 py-1.5':'p-3'}`}>
      <div className="min-w-0"><button onClick={onDetail} className="block w-full truncate text-left font-semibold hover:text-accent">{game.name}</button>
      {!compact && <p className="mt-1 truncate text-dim">{game.source} · {installationStatusLabel(game.installationStatus)}</p>}
      <p className={`mt-0.5 truncate text-dim ${compact?'text-xs':'text-sm'}`}>{game.last===null?'Play history unavailable':lastPlayed(game.last)} <span aria-hidden="true">·</span> {game.hours===null?'Playtime unavailable':`${game.hours.toFixed(1)}h`}</p></div>
      <div className="flex items-center">{onFavourite && list && <IconBtn icon="star" label={game.favourite?`Remove ${game.name} from favourites`:`Favourite ${game.name}`} onClick={onFavourite} active={game.favourite}/>}<IconBtn icon="play" label={game.launchable?`Launch ${game.name}`:'No verified launch target is available'} disabled={!game.launchable} onClick={onLaunch}/>{!compact && <IconBtn icon="more" label={`Manage ${game.name}`} onClick={onDetail}/>}</div>
    </div>
  </article>
}
function Dialog({title,onClose,children}: {title:string;onClose:()=>void;children:ReactNode}) {
  const dialog = useRef<HTMLDialogElement>(null)
  useEffect(()=>{const node=dialog.current;node?.showModal();return ()=>node?.close()},[])
  return <dialog ref={dialog} aria-label={title} onCancel={e=>{e.preventDefault();onClose()}} onClick={e=>{if(e.target===e.currentTarget)onClose()}} className="fixed inset-0 m-auto max-h-[88vh] w-[min(94vw,540px)] overflow-y-auto rounded-2xl border border-line bg-panel p-0 text-ink shadow-2xl open:animate-enter"><div className="p-5"><div className="mb-4 flex items-center justify-between gap-2"><h2 className="text-xl font-semibold">{title}</h2><IconBtn icon="close" label="Close dialog" onClick={onClose}/></div>{children}</div></dialog>
}
function Choice({label,selected,onClick}: {label:string;selected:boolean;onClick:()=>void}) {
  return <button type="button" aria-pressed={selected} onClick={onClick} className={`flex min-h-11 items-center justify-between gap-2 rounded-lg border px-3 text-left transition-colors ${selected?'border-accent/65 bg-accent/10 text-ink':'border-line bg-base text-dim hover:bg-card'}`}>{label}{selected && <Icon name="check" size={16} className="text-accent"/>}</button>
}
function Empty({title,detail,icon='search'}: {title:string;detail:string;icon?:string}) {
  const visibleDetail = title === 'No session activity' ? 'Use Game Performance to view observed session activity.' : detail
  return <div className={`${pageClass} grid justify-items-center gap-2 px-5 py-12 text-center`}><TileIcon name={icon} color="#a594ff"/><h3 className="font-semibold">{title}</h3><p className="text-dim">{visibleDetail}</p></div>
}

type Overlay = {kind:'search'|'commands'|'notifications'|'activity'|'system'|'profile'|'info'; id?:string; text?:string}
const config: Record<string,string[]> = { General:['Appearance','Language','Startup behaviour','Minimise to tray','Notifications'], Account:['Profile','Email','Password','Sessions','Sign out'], Applications:['Discovery settings','Default launch behaviour','Application directories'], Gaming:['Library settings','Playtime tracking','Game discovery'], 'Smart Modes':['Default mode','Automation preferences','Confirmation preferences'], Privacy:['Recording permissions','Telemetry preferences','Local data management','Data deletion'], System:['Hardware information','Performance settings','Storage management'], About:['Application version','Updates','Licences','Support'] }
const accents = [['Violet','#a594ff'],['Blue','#84b7ff'],['Mint','#69dfb7'],['Rose','#ff97b4']]
const suggestions = ['Explore device information','Browse planned integrations']

export default function App() {
  const isDesktop = isDesktopRuntime()
  const workspaceName = 'Local workspace'
  const [page,setPage] = useState('Overview')
  const [detail,setDetail] = useState<string|null>(null)
  const [overlay,setOverlay] = useState<Overlay|null>(null)
  const [games,setGames] = useState<Game[]>([])
  const [apps,setApps] = useState<DesktopApp[]>([])
  const [os,setOs] = useState<string|null>(null)
  const [accent,setAccent] = useState(accents[0][1])
  const [layout,setLayout] = useState('Balanced')
  const [collapsed,setCollapsed] = useState(false)
  const [toast,setToast] = useState('')
  const [toastKind,setToastKind] = useState<'success'|'error'>('success')
  const [now,setNow] = useState(()=>new Date())
  const [filter,setFilter] = useState('All Games')
  const [query,setQuery] = useState('')
  const [sort,setSort] = useState('Recently played')
  const [list,setList] = useState(false)
  const [setting,setSetting] = useState('General')
  const [preferences,setPreferences] = useState<Record<string,string|boolean>>({Notifications:true})
  const [preferencesLoaded,setPreferencesLoaded] = useState(false)
  const [settingsError,setSettingsError] = useState<string|null>(null)
  const [libraryLoading,setLibraryLoading] = useState(isDesktop)
  const [libraryRefreshing,setLibraryRefreshing] = useState(false)
  const [applicationError,setApplicationError] = useState<string|null>(null)
  const [applicationWarnings,setApplicationWarnings] = useState<string[]>([])
  const [gameError,setGameError] = useState<string|null>(null)
  const [gameWarnings,setGameWarnings] = useState<string[]>([])
  const [telemetry,setTelemetry] = useState<TelemetryState>(()=>isDesktopRuntime()?{status:'loading'}:{status:'browser'})
  const [gamingMonitor,setGamingMonitor] = useState<GamingMonitorState>(()=>isDesktopRuntime()?{status:'loading'}:{status:'browser'})
  const [monitoringConfig,setMonitoringConfig] = useState<MonitoringConfig>({pollingIntervalSeconds:3,historySampleIntervalSeconds:10})
  const [monitorConfigSaving,setMonitorConfigSaving] = useState(false)
  const [monitorConfigError,setMonitorConfigError] = useState<string|null>(null)
  const [notificationHistory,setNotificationHistory] = useState<string[]>([])
  const [refreshRequested,setRefreshRequested] = useState(0)
  const [telemetryRefreshing,setTelemetryRefreshing] = useState(false)
  const telemetryInFlight = useRef(false)
  const monitorErrorNotified = useRef(false)
  const lastWarningIds = useRef(new Set<string>())
  const libraryInFlight = useRef(false)
  const scroll = useRef<HTMLElement>(null)
  const toastTimer = useRef<ReturnType<typeof setTimeout>|null>(null)
  const go = (next:string,id:string|null=null) => { setPage(next);setDetail(id);setQuery('');setFilter(next==='Applications'?'All Apps':'All Games');setOverlay(null);scroll.current?.scrollTo(0,0) }
  const notify = (text:string,kind:'success'|'error'='success') => {
    if(kind==='success'&&preferences.Notifications===false)return
    setToastKind(kind)
    setToast(text)
    if(toastTimer.current)clearTimeout(toastTimer.current)
    toastTimer.current=setTimeout(()=>setToast(''),4500)
  }
  const refreshLibrary = useCallback(async () => {
    if(!isDesktop||libraryInFlight.current)return
    libraryInFlight.current=true
    setLibraryRefreshing(true)
    try {
      const [applications,games] = await Promise.allSettled([refreshApplications(),refreshGames()])
      if(applications.status==='fulfilled'){
        setApps(applications.value.items.filter(item=>item.kind==='application').map(toDesktopAppEntry))
        setApplicationWarnings([...new Set(applications.value.warnings)])
        setApplicationError(null)
      }else setApplicationError(`Application discovery failed: ${String(applications.reason)}`)
      if(games.status==='fulfilled'){
        setGames(games.value.items.filter(item=>item.kind==='game').map(item=>toGameEntry(item)))
        setGameWarnings([...new Set(games.value.warnings)])
        setGameError(null)
      }else setGameError(`Game discovery failed: ${String(games.reason)}`)
    } finally {
      libraryInFlight.current=false
      setLibraryLoading(false)
      setLibraryRefreshing(false)
    }
  },[isDesktop])
  useEffect(()=>{void refreshLibrary()},[refreshLibrary])
  useEffect(()=>{
    if(!isDesktop)return
    let active=true
    fetchPlatformInfo()
      .then(info=>{if(active)setOs(info.operatingSystemName)})
      .catch(cause=>{if(active)setSettingsError(`Platform information unavailable: ${String(cause)}`)})
    getUserPreferences()
      .then((saved:UserPreferences)=>{
        if(!active)return
        if(saved.accent)setAccent(saved.accent)
        if(saved.layout)setLayout(saved.layout)
        if(saved.sidebarCollapsed!==null)setCollapsed(saved.sidebarCollapsed)
        if(saved.gameView)setList(saved.gameView==='List')
        const notifications=saved.notifications
        if(typeof notifications==='boolean')setPreferences(current=>({...current,Notifications:notifications}))
        setPreferencesLoaded(true)
      })
      .catch(cause=>{if(active)setSettingsError(`Saved preferences could not be loaded: ${String(cause)}`)})
    return ()=>{active=false}
  },[isDesktop])
  useEffect(()=>{
    if(!isDesktop||!preferencesLoaded)return
    const timer=setTimeout(()=>{
      const saved:UserPreferences={
        accent,
        layout,
        sidebarCollapsed:collapsed,
        gameView:list?'List':'Grid',
        notifications:preferences.Notifications!==false,
      }
      saveUserPreferences(saved).catch(cause=>setSettingsError(`Preferences could not be saved: ${String(cause)}`))
    },300)
    return ()=>clearTimeout(timer)
  },[accent,collapsed,isDesktop,layout,list,preferences.Notifications,preferencesLoaded])
  useEffect(()=>{const interval=setInterval(()=>setNow(new Date()),15000);return ()=>{clearInterval(interval);if(toastTimer.current)clearTimeout(toastTimer.current)}},[])
  useEffect(()=>{
    if(!isDesktop)return
    let active=true
    fetchMonitoringConfig()
      .then(config=>{if(active)setMonitoringConfig(config)})
      .catch(cause=>{if(active)setMonitorConfigError(`Monitor settings could not be loaded: ${String(cause)}`)})
    return ()=>{active=false}
  },[isDesktop])
  useEffect(()=>{
    if(!isDesktopRuntime()){setTelemetry({status:'browser'});return}
    let active=true
    const refresh=async()=>{
      if(telemetryInFlight.current)return
      telemetryInFlight.current=true
      if(active)setTelemetryRefreshing(true)
      try{
        const dashboard:GamingDashboardData=await fetchGamingDashboard()
        if(active){
          setGamingMonitor({status:'live',dashboard})
          setTelemetry({status:'live',snapshot:dashboard.systemSnapshot,gpu:dashboard.gpuInformation,gpuError:dashboard.gpuInformation.unavailableReason})
          setMonitoringConfig(current=>current.pollingIntervalSeconds===dashboard.monitoringConfig.pollingIntervalSeconds&&current.historySampleIntervalSeconds===dashboard.monitoringConfig.historySampleIntervalSeconds?current:dashboard.monitoringConfig)
          monitorErrorNotified.current=false
          const announce=(message:string)=>{
            if(!preferencesLoaded||preferences.Notifications===false)return
            setNotificationHistory(current=>[message,...current].slice(0,20))
            notify(message)
          }
          for(const event of dashboard.sessionEvents){
            if(event.eventType==='active')announce(`Game detected — session started: ${event.gameName}`)
            else if(event.eventType==='observedExit')announce(`Game session ended: ${event.gameName} (process exit observed).`)
            else announce(`Tracking interrupted for ${event.gameName}; unobserved time was excluded.`)
          }
          const warningIds=new Set(dashboard.insights.filter(insight=>insight.severity==='warning'||insight.severity==='critical').map(insight=>insight.id))
          for(const insight of dashboard.insights){
            if(warningIds.has(insight.id)&&!lastWarningIds.current.has(insight.id)){
              announce(`Performance warning: ${insight.observation}`)
            }
          }
          lastWarningIds.current=preferences.Notifications===false?new Set<string>():warningIds
        }
      }catch(error){
        if(active){
          const message=error instanceof Error?error.message:String(error)
          setTelemetry({status:'error',message})
          setGamingMonitor({status:'error',message})
          if(!monitorErrorNotified.current&&preferencesLoaded&&preferences.Notifications!==false){
            const notice=`Gaming monitoring unavailable: ${message}`
            setNotificationHistory(current=>[notice,...current].slice(0,20))
            notify(notice)
          }
          monitorErrorNotified.current=true
        }
      }finally{
        telemetryInFlight.current=false
        if(active)setTelemetryRefreshing(false)
      }
    }
    void refresh()
    const interval=setInterval(()=>{void refresh()},Math.max(2,Math.min(10,monitoringConfig.pollingIntervalSeconds))*1000)
    return ()=>{active=false;clearInterval(interval)}
  },[isDesktop,monitoringConfig.pollingIntervalSeconds,preferences.Notifications,preferencesLoaded,refreshRequested])
  useEffect(()=>{const handle=(e:KeyboardEvent)=>{if((e.ctrlKey||e.metaKey)&&['k','p'].includes(e.key.toLowerCase())){e.preventDefault();setOverlay(current=>current?null:{kind:e.key.toLowerCase()==='k'?'search':'commands'})}};window.addEventListener('keydown',handle);return ()=>window.removeEventListener('keydown',handle)},[])

  const featured = games[0]
  const selectedGame = games.find(item=>item.id===detail)
  const selectedApp = apps.find(item=>item.id===detail)
  const recentGames = games.filter(item=>item.last!==null).sort((a,b)=>(a.last??99)-(b.last??99)).slice(0,4)
  const favApps = apps.filter(app=>app.favourite)
  const initials = 'L'
  const toggleFavorite = async (id:string,favorite:boolean,kind:'game'|'application') => {
    try {
      await setLibraryFavorite(id,!favorite)
      if(kind==='game')setGames(items=>items.map(item=>item.id===id?{...item,favourite:!favorite}:item))
      else setApps(items=>items.map(item=>item.id===id?{...item,favourite:!favorite}:item))
    } catch(cause) {
      notify(`Could not update favourite: ${String(cause)}`,'error')
    }
  }
  const launch = async (id:string) => {
    try {
      const result=await launchApplication(id)
      notify(`Application process ${result.processId} started.`)
    } catch(cause) {
      notify(`Launch failed: ${String(cause)}`,'error')
    }
  }
  const updateMonitoringConfig = async (next:MonitoringConfig) => {
    if(!isDesktop||monitorConfigSaving)return
    setMonitorConfigSaving(true)
    setMonitorConfigError(null)
    try {
      await saveMonitoringConfig(next)
      setMonitoringConfig(next)
      setRefreshRequested(value=>value+1)
    } catch(cause) {
      setMonitorConfigError(`Monitor settings could not be saved: ${String(cause)}`)
    } finally {
      setMonitorConfigSaving(false)
    }
  }
  const addGameDirectory = async () => {
    if(!isDesktop)return
    try {
      const path=await open({directory:true,multiple:false,title:'Choose a game directory'})
      if(typeof path!=='string')return
      const added=await addCustomGameDirectory(path)
      const addedGames=added.map(item=>toGameEntry(item))
      const addedIds=new Set(addedGames.map(item=>item.id))
      setGames(current=>[...current.filter(item=>!addedIds.has(item.id)),...addedGames])
      await refreshLibrary()
      notify(added.length?`${added.length} verified executable${added.length===1?'':'s'} added from the selected directory.`:'No supported executables were found in that directory.')
    } catch(cause) {
      notify(`Could not scan the selected game directory: ${String(cause)}`,'error')
    }
  }
  const addApplication = async () => {
    if(!isDesktop)return
    const isMac=os?.toLowerCase().includes('mac')??false
    try {
      const selected=await open({
        directory:isMac,
        multiple:false,
        title:'Choose an application',
        filters:isMac?undefined:[{name:'Windows applications',extensions:['exe']}],
      })
      if(typeof selected!=='string')return
      const item=await addCustomApplication(selected)
      setApps(current=>current.some(existing=>existing.id===item.id)?current.map(existing=>existing.id===item.id?toDesktopAppEntry(item):existing):[...current,toDesktopAppEntry(item)])
      await refreshLibrary()
      notify(`${item.name} was added from the selected application path.`)
    } catch(cause) {
      notify(`Could not add the selected application: ${String(cause)}`,'error')
    }
  }
  const controlWindow = async (control:'minimize'|'maximize'|'close') => {
    if(!isDesktop)return
    try {
      const window=getCurrentWindow()
      if(control==='minimize')await window.minimize()
      else if(control==='maximize')await window.toggleMaximize()
      else await window.close()
    } catch(cause) {
      notify(`Window action failed: ${String(cause)}`,'error')
    }
  }
  const avatar = <span className="grid size-8 shrink-0 place-items-center rounded-full border border-[#695b9f] bg-[#302747] text-xs font-bold text-[#e2d8ff]">{initials}</span>
  const date = new Intl.DateTimeFormat('en',{weekday:'long',month:'long',day:'numeric'}).format(now)
  const time = new Intl.DateTimeFormat('en',{hour:'numeric',minute:'2-digit'}).format(now)
  const status = telemetry.status==='live'?<span className="size-1.5 shrink-0 rounded-full bg-mint shadow-[0_0_9px_#43d9a365]"/>:<span className="size-1.5 shrink-0 rounded-full bg-dim"/>
  const close = () => setOverlay(null)
  const sectionFilter = (items:string[]) => <div className="flex flex-wrap gap-1.5" role="group" aria-label="Filter results">{items.map(item=><button key={item} aria-pressed={filter===item} onClick={()=>setFilter(item)} className={`min-h-11 rounded-lg px-3 font-medium transition-colors ${filter===item?'bg-accent/13 text-accent':'text-dim hover:bg-card hover:text-ink'}`}>{item}</button>)}</div>
  const feed = (_max:number) => <p className="py-3 text-sm text-dim">No local activity has been recorded.</p>
  const hardwareCards = <HardwareOverview state={telemetry} refreshing={telemetryRefreshing} onRefresh={()=>setRefreshRequested(value=>value+1)}/>
  const discoveryNotices = (error:string|null,warnings:string[],refreshText:string) => <>{!isDesktop&&<p role="status" className={`${pageClass} mb-3 p-3 text-dim`}>{describeLibraryAvailability(false,null,false)}</p>}{error&&<p role="alert" className="mb-3 rounded-xl border border-[#ff657a]/35 bg-[#ff657a]/10 p-3 text-[#ff95a4]">{error} <button type="button" className="ml-2 underline" disabled={!isDesktop||libraryRefreshing} onClick={()=>void refreshLibrary()}>Retry</button></p>}{warnings.map(warning=><p key={warning} role="status" className="mb-2 rounded-lg border border-line bg-card p-3 text-xs text-dim">{warning}</p>)}{libraryRefreshing&&<p role="status" className="mb-3 text-xs text-dim">{refreshText}</p>}</>

  const overview = () => <div className="animate-enter">
    <div className="mb-5 flex flex-wrap items-end justify-between gap-x-4 gap-y-2">
      <div><div className="mb-1.5 flex items-center gap-1.5 text-xs font-semibold tracking-[.15em] text-accent uppercase"><span className="h-px w-4 bg-accent"/> Your control centre</div><h1 className="text-[29px] leading-tight font-semibold tracking-[-.055em]">{now.getHours()<12?'Good morning':now.getHours()<18?'Good afternoon':'Good evening'}.</h1><p className="mt-1.5 text-dim">Everything you need for your next session.</p></div>
      <div className="mb-1 flex items-center gap-2 text-dim"><Icon name="calendar" size={16}/><span>{date}</span><span className="h-3 w-px bg-line"/><span className="tabular-nums">{time}</span></div>
    </div>
    <div className={`grid items-start gap-5 ${layout==='Focus'?'xl:grid-cols-[minmax(0,1fr)_290px]':'xl:grid-cols-[minmax(0,1fr)_320px] 2xl:grid-cols-[minmax(0,1fr)_350px]'}`}>
      <div className="grid min-w-0 gap-4">
        <article className="group relative isolate min-h-[235px] overflow-hidden rounded-[16px] border border-line bg-[radial-gradient(ellipse_at_75%_25%,#322653_0%,#181522_48%,#100f17_100%)]">
          <div className="pointer-events-none absolute inset-0 bg-[linear-gradient(90deg,#100d17_0%,#100d17ed_25%,#100d175c_65%,#100d170b_100%)]"/>
          <div className="relative flex min-h-[235px] max-w-[77%] flex-col items-start justify-center px-5 py-5 sm:px-6">
            <div className="mb-3 flex items-center gap-2 rounded-md border border-accent/30 bg-accent/10 px-2 py-1 text-xs font-semibold tracking-[.11em] text-accent uppercase"><Icon name="game" size={13}/> Your library</div>
            <h2 className="text-[clamp(27px,3.1vw,47px)] leading-none font-[800] tracking-[-.075em]">{featured?.name??'Make it yours.'}</h2>
            <p className="mt-2.5 text-sm text-[#d0cbd8]">{featured?(featured.launchable?'Ready to launch from its detected source.':'Installation detected; no launch target is available.'):'No supported game installations have been discovered yet.'}</p>
            <div className="mt-5 flex flex-wrap gap-2"><Btn primary icon="game" onClick={()=>go('Game Library')}>Open Game Library</Btn></div>
          </div>
        </article>
        <Section title="Quick Actions"><div className="grid grid-cols-2 gap-2.5 md:grid-cols-4">{[
          ['Game Library','Detected installs','game','#aa99ff',()=>go('Game Library')],
          ['Open Applications','App manager','apps','#77afff',()=>go('Applications')],
          ['Smart Modes','Launch groups','bolt','#ffbe69',()=>go('Smart Modes')],
          ['Ask ELQYRO AI','Coming soon','spark','#d8a2ff',()=>go('AI Assistant')],
        ].map(([label,sub,icon,color,action])=><button key={String(label)} onClick={action as ()=>void} className={`${pageClass} group flex min-h-[67px] min-w-0 items-center gap-2 px-2.5 py-2 text-left transition-colors hover:border-accent/50 hover:bg-card`}><TileIcon name={String(icon)} color={String(color)} size={34}/><span className="min-w-0"><span className="block text-sm leading-tight font-semibold">{String(label)}</span><span className="mt-0.5 block text-xs leading-tight text-dim">{String(sub)}</span></span></button>)}</div></Section>
        <Section title="Recently Played" action="View library" onClick={()=>go('Game Library')}>{recentGames.length?<div className="grid grid-cols-2 gap-2.5 md:grid-cols-4">{recentGames.map(game=><GameCard key={game.id} game={game} compact onDetail={()=>go('Game Library',game.id)} onLaunch={()=>launch(game.id)}/>)}</div>:<Empty title="No tracked play history" detail="Verified game processes create local sessions while ELQYRO is running." icon="clock"/>}</Section>
        <Section title="Favourite Applications" action="View all" onClick={()=>go('Applications')}><div className="grid grid-cols-2 gap-2.5 md:grid-cols-4">{favApps.map(app=><button key={app.id} disabled={!app.launchable} title={app.launchable?'Launch application':'No verified executable is available'} onClick={()=>void launch(app.id)} className={`${pageClass} flex min-h-[60px] items-center gap-2 px-2.5 text-left opacity-80 disabled:cursor-not-allowed`}><TileIcon name={app.icon} color={app.color} size={33}/><span className="min-w-0"><span className="block truncate font-semibold">{app.name}</span><span className="mt-0.5 block text-xs text-dim">{app.launchable?'Launch':'Launch unavailable'}</span></span></button>)}</div>{!favApps.length && <Empty title="No favourites yet" detail="Favourite a discovered application to pin it here."/>}</Section>
      </div>
      <aside aria-label="System and activity" className={`grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-1 ${layout==='Focus'?'xl:opacity-100':''}`}>
        {hardwareCards}
        <div className={`${pageClass} p-3.5`}><div className="flex items-center justify-between gap-2"><h2 className="text-[16px] font-semibold tracking-tight">Smart Modes</h2><Tag color={isDesktop?'mint':'dim'}>{isDesktop?'Available':'Desktop only'}</Tag></div><div className="mt-3 flex items-center gap-2.5"><TileIcon name="bolt" color="#a594ff" size={36}/><div><p className="font-semibold">Local launch groups</p><p className="mt-0.5 text-xs text-dim">Verified apps or games open; system settings are unchanged.</p></div><button onClick={()=>go('Smart Modes')} className="ml-auto min-h-11 rounded-lg px-2 font-semibold text-accent hover:bg-raised">Details</button></div></div>
        <div className={`${pageClass} px-3.5 pt-1.5 pb-2`}><div className="flex items-center justify-between"><h2 className="text-[16px] font-semibold tracking-tight">Recent Activity</h2><IconBtn icon="more" label="View all activity" onClick={()=>setOverlay({kind:'activity'})}/></div>{feed(3)}</div>
        <div className={`${pageClass} border-accent/25 p-3.5`}><div className="mb-2 flex items-center gap-2"><Icon name="spark" className="text-accent"/><h2 className="text-[16px] font-semibold">ELQYRO AI</h2><Tag>Coming soon</Tag></div><p className="text-sm text-dim">AI assistance and desktop actions are not implemented.</p></div>
      </aside>
    </div>
  </div>

  const header = (title:string,subtitle:string,actions?:ReactNode) => <div className="mb-6 flex flex-wrap items-end justify-between gap-3"><div><h1 className="text-[29px] font-semibold tracking-[-.045em]">{title}</h1><p className="mt-1 text-dim">{subtitle}</p></div>{actions && <div className="flex flex-wrap gap-2">{actions}</div>}</div>
  const library = () => {
    if(selectedGame) return <>{header(selectedGame.name,selectedGame.publisher,<Btn icon="back" onClick={()=>go('Game Library')}>Back to library</Btn>)}<div className="group relative isolate mb-5 min-h-60 overflow-hidden rounded-2xl border border-line"><Artwork game={selectedGame} hero/><div className="absolute inset-0 bg-gradient-to-r from-base via-base/55 to-transparent"/><div className="relative grid min-h-60 content-center justify-items-start gap-3 p-6"><Tag color={selectedGame.installed?'mint':'dim'}>{installationStatusLabel(selectedGame.installationStatus)}</Tag><h2 className="text-3xl font-bold">{selectedGame.name}</h2><Btn primary icon="play" disabled={!selectedGame.launchable} onClick={()=>void launch(selectedGame.id)}>{selectedGame.launchable?'Launch game':'Launch target unavailable'}</Btn></div></div><div className="grid gap-4 lg:grid-cols-2"><div className={`${pageClass} grid gap-3 p-4`}><h2 className="text-lg font-semibold">Game information</h2><p className="break-all text-dim">Location: {selectedGame.path||'Unavailable'}</p><p>Playtime: {selectedGame.hours===null?'Unavailable':`${selectedGame.hours.toFixed(1)}h`} · Last played: {selectedGame.last===null?'Unavailable':lastPlayed(selectedGame.last)}</p><Btn icon="star" onClick={()=>void toggleFavorite(selectedGame.id,selectedGame.favourite,'game')}>{selectedGame.favourite?'Remove favourite':'Add to favourites'}</Btn><p className="text-xs text-dim">Tracked sessions and playtime are available in Game Performance.</p><Btn icon="clock" onClick={()=>go('Game Performance')}>View sessions</Btn></div><Empty title="Game session history" detail="No sessions have been recorded for this game." icon="clock"/></div></>
    const filtered = games.filter(item=>item.name.toLowerCase().includes(query.toLowerCase())&&(filter==='Favourites'?item.favourite:filter==='Installed'?item.installed:filter==='Launchable'?item.launchable:filter==='Recently Played'?item.last!==null:true)).sort((a,b)=>sort==='Name A–Z'?a.name.localeCompare(b.name):sort==='Playtime'?(b.hours??-1)-(a.hours??-1):(a.last??99)-(b.last??99))
    const notices=discoveryNotices(gameError,gameWarnings,'Refreshing discovered games…')
    return <>{header('My Games',`${games.length} discovered games`,<div className="flex gap-2"><Btn icon="refresh" disabled={!isDesktop||libraryRefreshing} onClick={()=>void refreshLibrary()}>Refresh</Btn><Btn primary icon="plus" disabled={!isDesktop||libraryRefreshing} onClick={()=>void addGameDirectory()}>Add Game Folder</Btn></div>)}{notices}<div className={`${pageClass} mb-4 grid gap-2 p-3`}><div className="flex flex-wrap gap-2"><input className={`${inputClass} flex-1 min-w-40`} aria-label="Search games" placeholder="Search games…" value={query} onChange={e=>setQuery(e.target.value)}/><select aria-label="Sort games" className={`${inputClass} w-auto`} value={sort} onChange={e=>setSort(e.target.value)}>{['Recently played','Name A–Z','Playtime'].map(x=><option key={x}>{x}</option>)}</select><IconBtn icon="overview" label="Grid view" active={!list} onClick={()=>setList(false)}/><IconBtn icon="list" label="List view" active={list} onClick={()=>setList(true)}/></div>{sectionFilter(['All Games','Recently Played','Favourites','Installed','Launchable'])}</div>{libraryLoading?<div role="status" className="py-8 text-center text-dim">Discovering game installations…</div>:filtered.length?<div className={list?'grid gap-2':'grid gap-3 sm:grid-cols-2 xl:grid-cols-3 2xl:grid-cols-4'}>{filtered.map(game=><GameCard key={game.id} game={game} list={list} onDetail={()=>go('Game Library',game.id)} onLaunch={()=>void launch(game.id)} onFavourite={()=>void toggleFavorite(game.id,game.favourite,'game')}/>)}</div>:<Empty title={gameError?'Discovery could not be completed':'No games found'} detail={gameError?'Retry discovery after resolving the error.':'No verified game installations were found. Add a supported library or choose a custom game folder.'} icon="game"/>}</>
  }
  const appManager = () => {
    if(selectedApp)return <>{header(selectedApp.name,selectedApp.category,<Btn icon="back" onClick={()=>go('Applications')}>Back to applications</Btn>)}<div className={`${pageClass} grid max-w-2xl gap-4 p-5`}><TileIcon name={selectedApp.icon} color={selectedApp.color} size={56}/><p className="break-all text-dim">Installation location: {selectedApp.path||'Unavailable'}</p><Tag color={selectedApp.installationStatus==='verified'?'mint':'dim'}>{installationStatusLabel(selectedApp.installationStatus)}</Tag><p className="text-sm text-dim">Source: {selectedApp.source} · {selectedApp.launchable?'Verified executable available':'Executable unavailable'}</p><div className="flex flex-wrap gap-2"><Btn primary icon="play" disabled={!selectedApp.launchable} onClick={()=>void launch(selectedApp.id)}>{selectedApp.launchable?'Launch application':'Launch unavailable'}</Btn><Btn icon="star" onClick={()=>void toggleFavorite(selectedApp.id,selectedApp.favourite,'application')}>{selectedApp.favourite?'Remove favourite':'Add to favourites'}</Btn></div></div></>
    const categories = ['All Apps','Favourites',...new Set(apps.map(app=>app.category))]
    const filtered = apps.filter(app=>app.name.toLowerCase().includes(query.toLowerCase())&&(filter==='All Apps'||(filter==='Favourites'?app.favourite:app.category===filter)))
    const notices=discoveryNotices(applicationError,applicationWarnings,'Refreshing discovered applications…')
    return <>{header('Applications',`${apps.length} discovered applications`,<div className="flex gap-2"><Btn icon="refresh" disabled={!isDesktop||libraryRefreshing} onClick={()=>void refreshLibrary()}>Refresh</Btn><Btn primary icon="plus" disabled={!isDesktop||libraryRefreshing} onClick={()=>void addApplication()}>Add Application</Btn></div>)}{notices}<div className={`${pageClass} mb-4 grid gap-2 p-3`}><input className={inputClass} aria-label="Search applications" placeholder="Search applications…" value={query} onChange={e=>setQuery(e.target.value)}/>{sectionFilter(categories)}</div>{libraryLoading?<div role="status" className="py-8 text-center text-dim">Discovering installed applications…</div>:filtered.length?<div className="grid gap-3 sm:grid-cols-2 2xl:grid-cols-3">{filtered.map(app=><article key={app.id} className={`${pageClass} grid gap-3 p-4`}><div className="flex items-center gap-3"><TileIcon name={app.icon} color={app.color}/><div className="min-w-0 flex-1"><button onClick={()=>go('Applications',app.id)} className="text-left font-semibold hover:text-accent">{app.name}</button><p className="text-dim">{app.category}</p></div><IconBtn icon="star" label={app.favourite?`Remove ${app.name} from favourites`:`Favourite ${app.name}`} active={app.favourite} onClick={()=>void toggleFavorite(app.id,app.favourite,'application')}/></div><p className="truncate text-dim" title={app.path}>{app.path||'Location unavailable'}</p><div className="flex items-center justify-between gap-2"><Tag color={app.installationStatus==='verified'?'mint':'dim'}>{installationStatusLabel(app.installationStatus)}</Tag><div className="flex items-center"><Btn icon="play" disabled={!app.launchable} onClick={()=>void launch(app.id)}>{app.launchable?'Launch':'Launch unavailable'}</Btn><IconBtn icon="more" label={`Manage ${app.name}`} onClick={()=>go('Applications',app.id)}/></div></div></article>)}</div>:<Empty title={applicationError?'Discovery could not be completed':'No applications found'} detail={applicationError?'Retry discovery after resolving the error.':'No installed applications were discovered. You can add a verified application from its executable.'} icon="apps"/>}</>
  }
  const settingControl = (label:string) => {
    const optionValues:Record<string,string[]> = {'Library settings':['Grid','List']}
    if(label==='Appearance')return <div className="grid gap-3"><p className="text-sm text-dim">Platform: {os??'Detecting…'}</p><div className="flex flex-wrap gap-2">{accents.map(([title,value])=><Choice key={title} label={title} selected={accent===value} onClick={()=>setAccent(value)}/>)}</div><div className="flex flex-wrap gap-2">{['Balanced','Focus'].map(value=><Choice key={value} label={`${value} layout`} selected={layout===value} onClick={()=>setLayout(value)}/>)}</div></div>
    if(['Profile','Email','Password','Sessions','Sign out'].includes(label))return <p className="text-dim">Authentication and account management are not implemented. No account is connected.</p>
    if(label==='Hardware information')return hardwareCards
    if(label==='Application version')return <Tag>0.1.0</Tag>
    if(label==='Local data management')return <p className="text-dim">Discovered library entries, favorites, preferences, and Smart Mode configurations are stored in the local application database. No account data is stored.</p>
    if(label==='Support')return <Btn onClick={()=>go('Help and Support')}>Open help</Btn>
    if(label==='Minimise to tray')return <p className="text-dim">Minimize-to-tray is not implemented. Native minimize sends the window to the taskbar.</p>
    if(label==='Application directories')return <div className="flex flex-wrap items-center gap-2"><p className="w-full text-dim">Choose a custom executable or game folder. Selected paths are validated and saved locally.</p><Btn disabled={!isDesktop} onClick={()=>void addApplication()}>Add Application</Btn><Btn disabled={!isDesktop} onClick={()=>void addGameDirectory()}>Add Game Folder</Btn></div>
    if(label==='Game discovery')return <p className="text-dim">Steam, Epic, and supported Riot metadata are checked during library refresh. Xbox/Microsoft Store package discovery is unavailable.</p>
    if(label==='Playtime tracking')return <div className="grid gap-2"><p className="text-dim">Verified game-process sessions are tracked locally while ELQYRO is running. Gaps after an interrupted tracking period are excluded.</p><Btn onClick={()=>go('Game Performance')}>Open game performance</Btn></div>
    if(label==='Recording permissions')return <p className="text-dim">Screen recording is not implemented. ELQYRO does not record your screen.</p>
    if(label==='Performance settings')return <Btn onClick={()=>go('Game Performance')}>Open live monitoring settings</Btn>
    if(['Default mode','Automation preferences','Confirmation preferences','Default launch behaviour','Language','Startup behaviour','Discovery settings'].includes(label))return <p className="text-dim">This preference is not implemented yet; no system settings are changed.</p>
    if(label==='Telemetry preferences')return <p className="text-dim">Hardware metrics are read locally by the desktop app. No telemetry is sent to a service.</p>
    if(optionValues[label])return <select aria-label={label} className={inputClass} value={String(preferences[label]??optionValues[label][0])} onChange={e=>{setPreferences({...preferences,[label]:e.target.value});if(label==='Library settings')setList(e.target.value==='List')}}>{optionValues[label].map(value=><option key={value}>{value}</option>)}</select>
    if(['Data deletion','Storage management','Updates','Licences'].includes(label))return <p className="text-dim">{label} management is not implemented. This control is unavailable.</p>
    const enabled=Boolean(preferences[label]);return <button role="switch" aria-checked={enabled} aria-label={label} onClick={()=>setPreferences({...preferences,[label]:!enabled})} className="flex min-h-11 items-center gap-2 text-dim"><span className={`flex h-6 w-11 items-center rounded-full border p-0.5 ${enabled?'justify-end border-accent bg-accent':'border-line bg-base'}`}><span className={`size-4 rounded-full ${enabled?'bg-base':'bg-dim'}`}/></span>{enabled?'On':'Off'}</button>
  }
  const settings = () => <>{header('Settings','Preferences are stored locally on this device.')} {settingsError&&<p role="alert" className="mb-3 rounded-xl border border-[#ff657a]/35 bg-[#ff657a]/10 p-3 text-[#ff95a4]">{settingsError}</p>}<div className="grid gap-4 md:grid-cols-[180px_1fr]"><div className={`${pageClass} flex h-fit flex-wrap gap-1 p-2 md:grid`} aria-label="Settings categories">{Object.keys(config).map(item=><Choice key={item} label={item} selected={setting===item} onClick={()=>setSetting(item)}/>)}</div><div className={`${pageClass} grid gap-4 p-5`}><h2 className="text-lg font-semibold">{setting}</h2>{config[setting].map(label=><div key={label} className="grid min-w-0 gap-2 border-t border-line pt-3"><h3 className="font-semibold">{label}</h3><div>{settingControl(label)}</div></div>)}</div></div></>
  const preview = () => {
    const icon = allRoutes.find(item=>item[0]===page)?.[1]??'spark'
    return <>{header(page,'Explore what’s planned for ELQYRO.',<Tag>Coming soon</Tag>)}<div className="grid gap-4"><div className={`${pageClass} flex items-center gap-4 p-5`}><TileIcon name={icon} color="#a594ff" size={48}/><div><h2 className="text-lg font-semibold">A preview of {page}</h2><p className="mt-1 text-dim">This feature is planned. It does not launch applications or change device settings.</p></div></div><div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">{(future[page]??['Integration status','Setup options','Availability']).map((feature,i)=><article key={feature} className={`${pageClass} p-4`}><TileIcon name={['chart',icon,'clock'][i%3]} color={['#a594ff','#75afff','#43d9a3'][i%3]}/><h3 className="mt-3 font-semibold">{feature}</h3><p className="mt-1 text-dim">Coming soon.</p></article>)}</div></div></>
  }
  const designSystem = () => <>{header('Design System','ELQYRO reusable components, interface tokens and interaction states.')}<div className="grid gap-4"><div className={`${pageClass} p-4`}><h2 className="mb-3 text-lg font-semibold">Colour tokens</h2><div className="flex flex-wrap gap-3">{[['Base','#090a10'],['Sidebar','#0d0f17'],['Surface','#161927'],['Elevated','#1b1f30'],['Border','#262a3a'],['Violet','#8875ff'],['Blue','#5c9dff'],['Success','#43d9a3'],['Warning','#ffbe69'],['Error','#ff657a']].map(([title,color])=><div key={title} className="w-24"><div className="h-10 rounded-lg border border-line" style={{background:color}}/><p className="mt-1 font-medium">{title}</p><p className="text-dim">{color}</p></div>)}</div></div><div className={`${pageClass} p-4`}><h2 className="text-[29px] font-semibold">Page heading · Inter</h2><h3 className="mt-2 text-lg font-semibold">Section heading</h3><p className="mt-2 text-dim">Body text · 14 px. Spacing scale · 8 / 16 / 24 / 32 px. Card radius · 14 / 16 px.</p></div><div className={`${pageClass} flex flex-wrap items-center gap-3 p-4`}><Btn primary disabled>Primary button preview</Btn><Btn onClick={()=>setOverlay({kind:'info',text:'Component preview'})}>Open dialog</Btn><Btn disabled>Disabled</Btn><IconBtn icon="settings" label="Settings icon example" onClick={()=>go('Settings')}/><Tag>Preview</Tag><Tag color="dim">Unavailable</Tag><input disabled className={`${inputClass} max-w-56`} aria-label="Disabled text field preview" placeholder="Text field preview"/></div><div className="grid gap-4 md:grid-cols-2">{hardwareCards}<Empty title="No session activity" detail="Session history is unavailable until reliable playtime tracking is implemented." icon="clock"/></div></div></>
  const help = () => <>{header('Help and Support','ELQYRO desktop information and available features.')}<div className={`${pageClass} grid max-w-xl gap-4 p-5`}><h2 className="text-lg font-semibold">Available now</h2><p className="text-dim">Live CPU, memory, disk, supported GPU and network readings, verified game-process detection, local session tracking, bounded performance history, measured informational insights, installed application discovery, supported game discovery, verified launching, and local Smart Mode launch groups are available in the desktop app. GPU sensors, playtime before tracking, account features, AI, screen recording, FPS capture, and system-setting automation remain unavailable or unimplemented.</p><div className="flex flex-wrap gap-2"><Btn onClick={()=>setOverlay({kind:'system'})}>Device information</Btn><Btn onClick={()=>go('Game Performance')}>Game Performance</Btn><Btn onClick={()=>go('Design System')}>Design System</Btn></div></div></>
  const body = page==='Overview'?overview():page==='Game Library'?library():page==='Applications'?appManager():page==='Smart Modes'?<SmartModes applications={apps} games={games} isDesktop={isDesktop}/>:page==='Game Performance'?<GamePerformanceDashboard state={gamingMonitor} isDesktop={isDesktop} refreshing={telemetryRefreshing} config={monitoringConfig} configSaving={monitorConfigSaving} configError={monitorConfigError} onConfigChange={next=>void updateMonitoringConfig(next)} onRefresh={()=>setRefreshRequested(value=>value+1)}/>:page==='Stream Studio'?<StreamStudio isDesktop={isDesktop}/>:page==='Settings'?settings():page==='Help and Support'?help():page==='Design System'?designSystem():preview()
  const sidebarLink = (label:string,icon:string) => <button key={label} title={label} aria-label={label} aria-current={page===label?'page':undefined} onClick={()=>go(label)} className={`relative flex min-h-[37px] w-full items-center gap-2.5 rounded-lg px-2.5 text-left transition-colors ${collapsed?'justify-center px-0':''} ${page===label?'bg-[#211c37] font-semibold text-accent before:absolute before:-left-2.5 before:h-5 before:w-0.5 before:rounded-r before:bg-accent':'text-dim hover:bg-card hover:text-ink'}`}><Icon name={icon} size={16}/>{!collapsed && <span className="min-w-0 truncate">{label}</span>}{!collapsed&&page!==label&&future[label]&&<span className="ml-auto size-1 shrink-0 rounded-full bg-[#77718b]" title="Coming soon"/>}</button>
  const isMac = os?.toLowerCase().includes('mac')??false
  const windowControls = <div className={`flex shrink-0 items-center ${isMac?'order-first gap-2 pl-3 pr-2':'ml-1 border-l border-line'}`} aria-label="Native window controls">{(isMac?['close','minus','max']:['minus','max','close']).map((item,i)=>{const label=item==='minus'?'Minimize':item==='max'?'Maximize or restore':'Close ELQYRO';const action:'minimize'|'maximize'|'close'=item==='minus'?'minimize':item==='max'?'maximize':'close';return <button key={item} type="button" disabled={!isDesktop} title={isDesktop?label:'Available in the ELQYRO desktop app'} aria-label={label} onClick={()=>void controlWindow(action)} className={isMac?'relative grid size-5 place-items-center rounded-full before:absolute before:size-3 before:rounded-full before:bg-(--dot) hover:brightness-125 disabled:opacity-50':'grid h-11 w-9 place-items-center text-dim hover:bg-card disabled:opacity-40'} style={isMac?{'--dot':['#ff657a','#ffbe69','#43d9a3'][i]} as React.CSSProperties:undefined}>{!isMac&&<Icon name={item} size={13}/>}</button>})}</div>

  return <div style={{'--ui-accent':accent} as React.CSSProperties} className="h-dvh overflow-hidden bg-[#07080d]">
    <div className="mx-auto flex h-full w-full overflow-hidden bg-base">
      <aside className={`flex shrink-0 flex-col border-r border-line bg-side transition-[width] duration-200 ${collapsed?'w-[62px]':'w-[62px] md:w-[206px] xl:w-[222px]'}`} aria-label="Application sidebar">
        <div className={`flex h-16 shrink-0 items-center gap-2.5 border-b border-line/75 ${collapsed?'justify-center':'justify-center md:justify-start md:px-4'}`}><button onClick={()=>go('Overview')} aria-label="ELQYRO Overview" className="flex min-h-11 items-center gap-2.5"><Logo size={30}/>{!collapsed&&<span className="hidden text-[18px] font-[800] tracking-[.15em] md:block">ELQYRO</span>}</button>{!collapsed&&<span className="ml-auto hidden xl:block"><Tag color="dim">BETA</Tag></span>}</div>
        <nav aria-label="Main navigation" className={`min-h-0 flex-1 overflow-y-auto px-2.5 pt-3 pb-2 ${!collapsed?'max-md:[&_button]:justify-center max-md:[&_button]:px-0 max-md:[&_button>span]:hidden':''}`}>
          {groups.map(([title,...items])=><div key={title} className={collapsed?'mb-2 border-b border-line/60 pb-1':'mb-2.5'}>{!collapsed&&<div className="mb-0.5 hidden px-2.5 text-xs leading-5 font-semibold tracking-[.1em] text-dim uppercase md:block">{title}</div>}{items.map(([label,icon])=>sidebarLink(label,icon))}</div>)}
        </nav>
        <div className={`shrink-0 border-t border-line px-2.5 py-1.5 ${!collapsed?'max-md:[&_button]:justify-center max-md:[&_button]:px-0 max-md:[&_button>span:not(:first-child)]:hidden':''}`}>{sidebarLink('Settings','settings')}{sidebarLink('Help and Support','help')}<button aria-label="Local workspace details" onClick={()=>setOverlay({kind:'profile'})} className={`mt-1 flex min-h-11 w-full items-center gap-2 rounded-lg hover:bg-card ${collapsed?'justify-center':'px-1.5'}`}>{avatar}{!collapsed&&<span className="hidden min-w-0 flex-1 text-left md:block"><span className="block truncate font-semibold">{workspaceName}</span><span className="block text-xs text-dim">Guest · Stored locally</span></span>}{!collapsed&&<span className="hidden text-dim md:block"><Icon name="down" size={13}/></span>}</button></div>
      </aside>
      <div className="flex min-w-0 flex-1 flex-col">
        <header className="flex h-16 shrink-0 items-center gap-1 border-b border-line/85 bg-[#0e1018] px-2 md:gap-2 md:px-4">
          <IconBtn icon="collapse" label={collapsed?'Expand sidebar':'Collapse sidebar'} onClick={()=>setCollapsed(!collapsed)}/><span className="hidden h-5 w-px bg-line md:block"/><span className="min-w-0 flex-1 truncate pl-1 text-sm font-semibold md:pl-2">{page}</span>
          <button onClick={()=>setOverlay({kind:'search'})} aria-label="Global search" className="flex min-h-11 shrink-0 items-center gap-2 rounded-lg border border-transparent px-2 text-dim hover:border-line hover:bg-card md:w-[235px] md:justify-start md:border-line md:bg-base md:px-3"><Icon name="search" size={16}/><span className="hidden md:block">Search anything...</span><kbd className="ml-auto hidden rounded border border-line bg-raised px-1 text-xs font-medium md:block">Ctrl K</kbd></button>
          <IconBtn icon="command" label="Command palette" onClick={()=>setOverlay({kind:'commands'})}/>
          <div className="relative"><IconBtn icon="bell" label="Notifications" onClick={()=>setOverlay({kind:'notifications'})}/></div>
          <button onClick={()=>setOverlay({kind:'system'})} className="hidden min-h-11 items-center gap-1.5 whitespace-nowrap rounded-lg px-2 text-dim hover:bg-card lg:flex">{status} <span>System status</span></button>
          <span className="hidden md:block"><IconBtn icon="settings" label="Settings shortcut" onClick={()=>go('Settings')}/></span>
          <button aria-label="Open user menu" className="hidden size-11 place-items-center rounded-lg hover:bg-card sm:grid" onClick={()=>setOverlay({kind:'profile'})}>{avatar}</button>{windowControls}
        </header>
        <main ref={scroll} className={`min-h-0 flex-1 overflow-y-auto ${layout==='Focus'?'bg-[#0b0c14]':''}`}><div key={`${page}-${detail}`} className={`mx-auto w-full animate-enter px-3 pt-5 pb-6 sm:px-5 ${layout==='Focus'?'max-w-[1230px]':'max-w-[1640px]'} xl:px-6`}>{body}</div></main>
      </div>
    </div>
    {overlay&&(overlay.kind==='search'||overlay.kind==='commands')&&<CommandPalette kind={overlay.kind} close={close} games={games} apps={apps} go={go} actions={[['Device information',()=>setOverlay({kind:'system'})],['Smart Modes',()=>go('Smart Modes')],['Design System',()=>go('Design System')]]}/>}
    {overlay&&['notifications','activity','system','profile','info'].includes(overlay.kind)&&<Dialog title={overlay.kind==='system'?'System Status':overlay.kind==='profile'?'Local workspace':overlay.kind==='notifications'?'Notifications':overlay.kind==='info'?overlay.text??'Information':'Recent Activity'} onClose={close}>{overlay.kind==='system'?hardwareCards:overlay.kind==='profile'?<div className="grid gap-3"><div className="flex items-center gap-3">{avatar}<div><p className="font-semibold">Local workspace</p><p className="text-dim">Authentication is not implemented. No account is connected.</p></div></div></div>:overlay.kind==='notifications'?notificationHistory.length?<ul className="grid gap-2">{notificationHistory.map((message,index)=><li key={`${index}-${message}`} className={`${pageClass} p-3 text-sm`}>{message}</li>)}</ul>:<Empty title="No notifications" detail="Game and important performance notifications will appear here when measured events occur." icon="bell"/>:overlay.kind==='info'?<p className="text-dim">This feature is planned. No device or account changes are made.</p>:feed(10)}</Dialog>}
    {toast&&<div role={toastKind==='error'?'alert':'status'} className={`fixed right-4 bottom-4 z-20 flex max-w-[calc(100vw-2rem)] animate-enter items-center gap-2 rounded-xl border py-1 pl-3 shadow-2xl ${toastKind==='error'?'border-[#ff657a]/35 bg-[#321a23] text-[#ff95a4]':'border-line bg-raised'}`}><TileIcon name={toastKind==='error'?'close':'check'} color={toastKind==='error'?'#ff657a':'#43d9a3'} size={29}/><span>{toast}</span><IconBtn icon="close" label="Dismiss notification" onClick={()=>setToast('')}/></div>}
  </div>
}

function CommandPalette({kind,close,games,apps,go,actions}: {kind:string;close:()=>void;games:Game[];apps:DesktopApp[];go:(page:string,id?:string)=>void;actions:[string,()=>void][]}) {
  const [query,setQuery] = useState('')
  const entries: {name:string;icon:string;hint:string;action:()=>void}[] = [
    ...(kind==='commands'?actions.map(([name,action])=>({name,icon:'command',hint:'Command',action})):[]),
    ...allRoutes.map(([name,icon])=>({name,icon,hint:'Page',action:()=>go(name)})),
    ...games.map(item=>({name:item.name,icon:'game',hint:'Game',action:()=>go('Game Library',item.id)})),
    ...apps.map(item=>({name:item.name,icon:item.icon,hint:'Application',action:()=>go('Applications',item.id)})),
    ...['Settings','Help and Support','Design System'].map(name=>({name,icon:'settings',hint:'Page',action:()=>go(name)})),
  ]
  const results=entries.filter(item=>item.name.toLowerCase().includes(query.toLowerCase())).slice(0,9)
  return <Dialog title={kind==='search'?'Global search':'Command palette'} onClose={close}><form onSubmit={e=>{e.preventDefault();results[0]?.action()}}><input autoFocus className={inputClass} placeholder="Search pages, games and applications…" aria-label="Search workspace" value={query} onChange={e=>setQuery(e.target.value)}/></form><div className="mt-2 grid gap-1">{results.map((item,i)=><button key={`${item.name}-${i}`} onClick={item.action} className="flex min-h-11 items-center gap-2 rounded-lg px-2 text-left hover:bg-raised"><Icon name={item.icon} className="text-accent"/><span className="flex-1">{item.name}</span><span className="text-dim">{item.hint}</span></button>)}{!results.length&&<p className="p-3 text-dim">No matching results.</p>}</div></Dialog>
}
