interface Action {
  label: string
  run: () => void
}

let message = $state('')
let action = $state.raw<Action>()
let timer: ReturnType<typeof setTimeout> | undefined

export const toast = {
  get message() {
    return message
  },
  get action() {
    return action
  },
  show(text: string, next?: Action) {
    message = text
    action = next
    clearTimeout(timer)
    timer = setTimeout(toast.hide, 5000)
  },
  hide() {
    message = ''
    action = undefined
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
