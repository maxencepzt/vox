let message = $state('')
let timer: ReturnType<typeof setTimeout> | undefined

export const toast = {
  get message() {
    return message
  },
  show(text: string) {
    message = text
    clearTimeout(timer)
    timer = setTimeout(() => (message = ''), 5000)
  },
}

/** Lance une action et montre son erreur, déjà rédigée en français par le code Rust. */
export async function attempt<T>(action: Promise<T>): Promise<T | undefined> {
  try {
    return await action
  } catch (error) {
    toast.show(String(error))
  }
}
