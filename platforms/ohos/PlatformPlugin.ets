import { common } from '@kit.AbilityKit'
import { UIContext } from '@kit.ArkUI'
import { Bridge } from './Bridge'
import { BufferWriter } from './Arguments'
import { loadModule } from './Modules'
import { buildView } from './Builders'
import { OhosHost, OhosViewContent } from './Host'
import { SdkView } from './Views'
import { SdkPage } from './Pages'
import { portable, EventQueue } from './Transport'

let runtime: Bridge | undefined
const events = new EventQueue()
const pages = new Map<string, SdkPage>()
const reasons = new Map<string,Promise<string>>()
function notify(name:string, args:Object[], needsReply:boolean): Promise<Object|null> {
  return events.notify(name,args,needsReply)
}
class EmbeddedView {
  id: string
  content: OhosViewContent
  x: number
  y: number
  width: number
  height: number
  clip: number[]
  layer: number
  constructor(id:string,content:OhosViewContent,rect:number[],clip?:number[],layer?:number) {
    this.clip=clip ?? [0,0,rect[2],rect[3]]
    this.layer=layer ?? 0
    this.id=id
    this.content=content
    this.x=rect[0]
    this.y=rect[1]
    this.width=rect[2]
    this.height=rect[3]
  }
}
function update(view?: EmbeddedView, remove?:string): void {
  const old = AppStorage.get<EmbeddedView[]>('rs.maui.ohos.embedded') ?? []
  const items=old.filter((v:EmbeddedView):boolean=>v.id!==remove && v.id!==view?.id)
  if(view)items.push(view)
  AppStorage.setOrCreate('rs.maui.ohos.embedded',items)
}
@Component
struct Embedded {
  @StorageLink('rs.maui.ohos.embedded') items: EmbeddedView[] = []
  build(){
    ForEach(this.items, (item:EmbeddedView)=>{
      Stack({alignContent:Alignment.TopStart}) {
        SdkView({content:item.content}).position({x:-item.clip[0],y:-item.clip[1]}).width(item.width).height(item.height)
      }.position({x:item.x+item.clip[0],y:item.y+item.clip[1]}).width(item.clip[2]).height(item.clip[3]).clip(true).zIndex(item.layer)
    },(item:EmbeddedView)=>JSON.stringify([item.id,item.x,item.y,item.width,item.height,item.clip,item.layer]))
  }
}
@Builder
export function MauiPluginView() { Embedded() }
export function detach(): void {
  for (const page of pages.values()) page.finish('detached')
  pages.clear()
  reasons.clear()
  events.detach()
  AppStorage.setOrCreate<EmbeddedView[]>('rs.maui.ohos.embedded',[])
  runtime?.dispose()
  runtime = undefined
}
export async function invoke(method:string, args:Object[], context:common.UIAbilityContext, ui:UIContext):Promise<Object|null>{
  if (!runtime) runtime = new Bridge(loadModule, notify, OhosHost.value, buildView)
  const host = runtime
  host.setContext(context)
  const id=args[0] as string
  switch (method) {
    case 'enqueue': {
      const writer = host.resolveHandle(args[0]) as BufferWriter
      writer.enqueue(new Uint8Array(args[1] as ArrayBuffer))
      return null
    }
    case 'canIUse': return canIUse(id)
    case 'release': host.release(args[0]);return null
    case 'forget': events.forget(id);await host.forgetCallback(id);return null
    case 'dispatch': return portable(await host.dispatch(args[0],():boolean=>runtime===host))
    case 'next': return events.next()
    case 'reply': events.reply(args[0] as number,args[1]);return null
    case 'place':update(new EmbeddedView(id,host.resolveHandle(args[1]) as OhosViewContent,args[2] as number[],args[3] as number[],args[4] as number));return null
    case 'hide':update(undefined,id);return null
    case 'open': {
      const content=host.resolveHandle(args[1]) as OhosViewContent
      let end:(reason:string)=>void=()=>{}
      const closed=new Promise<string>(resolve=>{end=resolve})
      const page=new SdkPage(id,content,(result:string)=>{pages.delete(id);end(result)})
      pages.set(id,page)
      reasons.set(id,closed)
      try {await page.open(context)} catch(e) {page.finish('detached');reasons.delete(id);throw e as Error}
      return null
    }
    case 'close':pages.get(id)?.close();return null
    case 'closed': {
      const result=await reasons.get(id)
      reasons.delete(id)
      return result ?? 'detached'
    }
    default:throw new Error('Unsupported OHOS operation')
  }
}
