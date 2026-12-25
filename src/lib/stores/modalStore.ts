import { writable } from "svelte/store";

export type ModalName = "downloads" | "extensions" | "about";

export const activeModal = writable<ModalName | null>(null);

export function openModal(name: ModalName) {
  activeModal.set(name);
}

export function closeModal() {
  activeModal.set(null);
}
