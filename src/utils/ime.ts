/** IME 组字中，或刚确认候选后立刻冒出的 Enter，都不该当发送。 */
export function isImeKeyEvent(e: KeyboardEvent) {
  return e.isComposing || e.keyCode === 229 || (e as KeyboardEvent & { keyIdentifier?: string }).keyIdentifier === 'Unidentified'
}

export function createImeGate(ms = 180) {
  let composing = false
  let ignoreUntil = 0
  return {
    start() {
      composing = true
    },
    end() {
      composing = false
      ignoreUntil = Date.now() + ms
    },
    blocked(e?: KeyboardEvent) {
      if (composing) return true
      if (e && isImeKeyEvent(e)) return true
      return Date.now() < ignoreUntil
    },
  }
}
