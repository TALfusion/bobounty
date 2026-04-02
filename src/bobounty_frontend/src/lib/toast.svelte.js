let nextId = 0;
let toasts = $state([]);

export function getToasts() {
  return toasts;
}

export function toast(message, type = 'info', duration = 3000) {
  const id = nextId++;
  toasts.push({ id, message, type });
  setTimeout(() => dismiss(id), duration);
  return id;
}

export function toastSuccess(message, duration = 3000) {
  return toast(message, 'success', duration);
}

export function toastError(message, duration = 4000) {
  return toast(message, 'error', duration);
}

export function dismiss(id) {
  toasts = toasts.filter(t => t.id !== id);
}
