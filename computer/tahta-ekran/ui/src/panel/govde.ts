// What a unit is for decides its body, and each body has a light of its own, as the pedals on one board do.
export type Body = { name: string; colour: [number, number, number]; light: [number, number, number]; onLight?: [number, number, number]; scan: 'metal' | 'paint'; of: RegExp | null }

const GREEN_LIGHT: Body['light'] = [0.1, 0.72, 0.06]

/** `scan` says how the case is finished: brushed and anodised, or painted over a fine grain. */
export const BODIES: Body[] = [
  { name: 'grafit', colour: [0.2, 0.212, 0.232], light: [0.1, 0.36, 0.8], scan: 'metal', of: null },
  { name: 'bordo', colour: [0.285, 0.125, 0.13], light: [0.85, 0.07, 0.04], onLight: GREEN_LIGHT, scan: 'paint', of: /koruma|gizlilik|kilid|oturum|hesap|kapalı site|güç|yeniden başlat|güncelleme|kapılar|ulaşılan/ },
  { name: 'lacivert', colour: [0.155, 0.205, 0.28], light: [0.3, 0.55, 0.85], scan: 'paint', of: /kablo|ağ|bluetooth|bağlantı|adres|usb|yazıcı|yazdır/ },
  { name: 'krem', colour: [0.66, 0.625, 0.55], light: [0.85, 0.28, 0.02], scan: 'paint', of: /senaryo|görev|sabah|akşam|gece|saat|adımlar|açılış sayfası|yer imleri/ },
  { name: 'gumus', colour: [0.77, 0.79, 0.82], light: [0.04, 0.33, 0.9], scan: 'metal', of: /sistem|sıcaklık|bellek|bilgi|yer kaplayan|son açılış|açılıp|olay|denetim|pencereler/ },
  { name: 'zeytin', colour: [0.215, 0.265, 0.205], light: GREEN_LIGHT, scan: 'paint', of: /görüntü|hoparlör|mikrofon|duvar|yazı tip|hızlı|ışığı|dil|ayar/ },
]

/** A healthy on state uses the device light unless its body reserves another colour for it. */
export const onLightOf = (body: Body): Body['light'] => body.onLight ?? body.light

/** The body a unit takes: the one its page names (a title a person typed says nothing about the unit), or else
    the one its printed title belongs to. */
export const bodyOf = (title: string, named?: string): Body => {
  const text = title.toLocaleLowerCase('tr')
  return BODIES.find((b) => b.name === named) ?? BODIES.find((b) => b.of?.test(text)) ?? BODIES[0]!
}
