// The MAUI host transports JSON, so bytes and Map-backed records need explicit conversion.
export function portable(value: unknown): Object | null {
  if (value === undefined || value === null) return null
  if (value instanceof Map) return Object.fromEntries(Array.from(value.entries(), ([k,v]) => [k,portable(v)]))
  if (value instanceof Uint8Array) return Array.from(value)
  if (Array.isArray(value)) return value.map(portable)
  return value as Object
}

interface Event {
  sequence: number
  name: string
  args: Object
  needsReply: boolean
}
type Reply = (value: Object | null) => void

// A synchronous callback has already returned its fixed value to the OS.
// Such events need queue space only until they have been consumed.
export class EventQueue {
  private sequence = 0
  private queue: Event[] = []
  private readers: Reply[] = []
  private pending = new Map<number, { name: string, resolve: Reply }>()
  notify(name: string, args: Object[], needsReply: boolean): Promise<Object|null> {
    if (this.queue.length >= 512 || (needsReply && this.pending.size >= 512)) {
      return Promise.reject(new Error('Too many unhandled HarmonyOS events'))
    }
    const event: Event = {sequence: ++this.sequence, name, args: portable(args) ?? [], needsReply}
    return new Promise(resolve => {
      if (needsReply) this.pending.set(event.sequence, { name, resolve })
      const reader = this.readers.shift()
      if (reader) reader(event)
      else this.queue.push(event)
      if (!needsReply) resolve(null)
    })
  }
  next(): Promise<Object|null> {
    const event = this.queue.shift()
    return event ? Promise.resolve(event) : new Promise(resolve => this.readers.push(resolve))
  }
  reply(id: number, value: Object|null): void {
    const item = this.pending.get(id)
    if (!item) throw new Error('Callback already completed or released')
    this.pending.delete(id)
    item.resolve(value)
  }
  forget(name: string): void {
    this.queue = this.queue.filter(event => event.name !== name)
    for (const [id, item] of this.pending) if (item.name === name) this.reply(id, null)
  }
  detach(): void {
    for (const reader of this.readers.splice(0)) reader(null)
    for (const item of this.pending.values()) item.resolve(null)
    this.pending.clear()
    this.queue = []
  }
}
