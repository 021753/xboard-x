export type AccentId =
  | 'ink'
  | 'slate'
  | 'indigo'
  | 'blue'
  | 'teal'
  | 'green'
  | 'amber'
  | 'orange'
  | 'red'
  | 'pink'
  | 'violet'

export interface AccentPreset {
  id: AccentId
  name: string
  color: string
}

export interface ResolvedAccent {
  id: string
  primary: string
  hover: string
  pressed: string
  suppl: string
  soft: string
  border: string
  onPrimary: string
}

export const ACCENT_PRESETS: AccentPreset[] = [
  { id: 'ink', name: '墨黑', color: '#111111' },
  { id: 'slate', name: '石板', color: '#475569' },
  { id: 'indigo', name: '靛蓝', color: '#4f46e5' },
  { id: 'blue', name: '海蓝', color: '#2563eb' },
  { id: 'teal', name: '青绿', color: '#0d9488' },
  { id: 'green', name: '翠绿', color: '#16a34a' },
  { id: 'amber', name: '琥珀', color: '#d97706' },
  { id: 'orange', name: '橙红', color: '#ea580c' },
  { id: 'red', name: '朱红', color: '#dc2626' },
  { id: 'pink', name: '玫红', color: '#db2777' },
  { id: 'violet', name: '紫罗兰', color: '#7c3aed' },
]

function clamp(n: number) {
  return Math.max(0, Math.min(255, Math.round(n)))
}

function parseHex(hex: string): [number, number, number] | null {
  const raw = hex.replace('#', '').trim()
  const full = raw.length === 3 ? raw.split('').map((c) => c + c).join('') : raw
  if (!/^[0-9a-fA-F]{6}$/.test(full)) return null
  return [
    Number.parseInt(full.slice(0, 2), 16),
    Number.parseInt(full.slice(2, 4), 16),
    Number.parseInt(full.slice(4, 6), 16),
  ]
}

function toHex(r: number, g: number, b: number) {
  return `#${[r, g, b].map((n) => clamp(n).toString(16).padStart(2, '0')).join('')}`
}

function mix(hex: string, other: string, amount: number) {
  const a = parseHex(hex)
  const b = parseHex(other)
  if (!a || !b) return hex
  return toHex(
    a[0] + (b[0] - a[0]) * amount,
    a[1] + (b[1] - a[1]) * amount,
    a[2] + (b[2] - a[2]) * amount,
  )
}

function rgba(hex: string, alpha: number) {
  const rgb = parseHex(hex)
  if (!rgb) return hex
  return `rgba(${rgb[0]}, ${rgb[1]}, ${rgb[2]}, ${alpha})`
}

function luminance(hex: string) {
  const rgb = parseHex(hex)
  if (!rgb) return 0
  const [r, g, b] = rgb.map((c) => {
    const s = c / 255
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4
  })
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}

function fromColor(color: string, isDark: boolean): Omit<ResolvedAccent, 'id'> {
  const primary = isDark ? mix(color, '#ffffff', 0.22) : color
  const hover = isDark ? mix(color, '#ffffff', 0.34) : mix(color, '#000000', 0.1)
  const pressed = isDark ? mix(color, '#ffffff', 0.08) : mix(color, '#000000', 0.18)
  const suppl = isDark ? mix(color, '#ffffff', 0.28) : mix(color, '#ffffff', 0.16)
  return {
    primary,
    hover,
    pressed,
    suppl,
    soft: rgba(primary, isDark ? 0.16 : 0.1),
    border: rgba(primary, isDark ? 0.36 : 0.28),
    onPrimary: luminance(primary) > 0.55 ? '#111111' : '#ffffff',
  }
}

export function resolveAccent(id: string | undefined, isDark: boolean): ResolvedAccent {
  const raw = (id || 'ink').trim()
  if (raw.startsWith('#')) {
    return { id: raw, ...fromColor(raw, isDark) }
  }
  const preset = ACCENT_PRESETS.find((item) => item.id === raw) ?? ACCENT_PRESETS[0]!
  if (preset.id === 'ink') {
    if (isDark) {
      return {
        id: 'ink',
        primary: '#f5f5f5',
        hover: '#ffffff',
        pressed: '#d4d4d4',
        suppl: '#e5e5e5',
        soft: 'rgba(255, 255, 255, 0.08)',
        border: 'rgba(255, 255, 255, 0.16)',
        onPrimary: '#111111',
      }
    }
    return {
      id: 'ink',
      primary: '#111111',
      hover: '#000000',
      pressed: '#262626',
      suppl: '#404040',
      soft: 'rgba(0, 0, 0, 0.06)',
      border: 'rgba(0, 0, 0, 0.12)',
      onPrimary: '#ffffff',
    }
  }
  return { id: preset.id, ...fromColor(preset.color, isDark) }
}

export function applyAccentVars(accent: ResolvedAccent) {
  const root = document.documentElement
  root.style.setProperty('--xb-primary', accent.primary)
  root.style.setProperty('--xb-primary-hover', accent.hover)
  root.style.setProperty('--xb-primary-soft', accent.soft)
  root.style.setProperty('--xb-primary-border', accent.border)
  root.style.setProperty('--xb-on-primary', accent.onPrimary)
}
