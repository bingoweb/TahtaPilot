// What the phone may send to the board, shared by the sender, the server and
// contracts/schema/v2. Adding an extension: docs/CONVENTIONS.md
// "Sözleşme değişikliği sırası".

export const MATERIAL_ID_PATTERN = /^[A-Za-z0-9_-]{22}$/
export const PAIRING_ID_PATTERN = /^[A-Za-z0-9_-]{22}$/
export const MEDIA = ['pdf', 'image', 'video', 'audio'] as const
export type Media = (typeof MEDIA)[number]
export const MATERIAL_EXTENSIONS = {
  pdf: ['pdf'],
  office: ['docx', 'doc', 'odt', 'rtf', 'txt', 'pptx', 'ppt', 'ppsx', 'odp', 'xlsx', 'xls', 'ods'],
  image: ['jpg', 'png', 'webp', 'gif'],
  video: ['mp4', 'webm', 'mov'],
  audio: ['mp3', 'm4a', 'wav', 'ogg'],
} as const
export type MaterialExtension = (typeof MATERIAL_EXTENSIONS)[keyof typeof MATERIAL_EXTENSIONS][number]
