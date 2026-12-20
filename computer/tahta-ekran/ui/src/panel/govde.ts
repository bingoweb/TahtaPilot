// What a unit is for decides its body, and each body has a light of its own, as the pedals on one board do.
export type Body = { name: string; colour: [number, number, number]; light: [number, number, number]; onLight?: [number, number, number]; of: RegExp | null }

const GREEN_LIGHT: Body['light'] = [0.1, 0.72, 0.06]

export const BODIES: Body[] = [
  { name: 'grafit', colour: [0.2, 0.222, 0.248], light: [0.1, 0.36, 0.8], of: null },
  { name: 'bordo', colour: [0.34, 0.19, 0.2], light: [0.85, 0.07, 0.04], onLight: GREEN_LIGHT, of: /koruma|gizlilik|kilid|oturum|hesap|kapalı site|güç|yeniden başlat|güncelleme|kapılar|ulaşılan/ },
  { name: 'lacivert', colour: [0.2, 0.275, 0.4], light: [0.3, 0.55, 0.85], of: /kablo|ağ|bluetooth|bağlantı|adres|usb|yazıcı|yazdır/ },
  { name: 'krem', colour: [0.93, 0.87, 0.74], light: [0.85, 0.28, 0.02], of: /senaryo|görev|sabah|akşam|gece|saat|adımlar|açılış sayfası|yer imleri/ },
  { name: 'gumus', colour: [0.95, 0.97, 1.0], light: [0.04, 0.33, 0.9], of: /sistem|sıcaklık|bellek|bilgi|yer kaplayan|son açılış|açılıp|olay|denetim|pencereler/ },
  { name: 'zeytin', colour: [0.35, 0.43, 0.33], light: GREEN_LIGHT, of: /görüntü|hoparlör|mikrofon|duvar|yazı tip|hızlı|ışığı|dil|ayar/ },
]

/** A healthy on state uses the device light unless its body reserves another colour for it. */
export const onLightOf = (body: Body): Body['light'] => body.onLight ?? body.light

/** The body a unit takes: the one its page names (a title a person typed says nothing about the unit), or else
    the one its printed title belongs to. */
export const bodyOf = (title: string, named?: string): Body => {
  const text = title.toLocaleLowerCase('tr')
  return BODIES.find((b) => b.name === named) ?? BODIES.find((b) => b.of?.test(text)) ?? BODIES[0]!
}
