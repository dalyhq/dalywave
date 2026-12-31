/** На сервере снимок всё равно ужмётся до этого */
const SIDE = 1600

/** Снимок экрана для сообщения: небольшой JPEG в base64. Не картинка — ошибка */
export async function shotOf(file: Blob): Promise<string> {
  const img = await createImageBitmap(file)
  const k = Math.min(1, SIDE / Math.max(img.width, img.height))
  const canvas = document.createElement('canvas')
  canvas.width = Math.round(img.width * k)
  canvas.height = Math.round(img.height * k)
  canvas.getContext('2d')!.drawImage(img, 0, 0, canvas.width, canvas.height)
  img.close()
  return canvas.toDataURL('image/jpeg', 0.85).split(',')[1]!
}
