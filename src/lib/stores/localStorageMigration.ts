/** old builds kept their data in local storage; hands it to `save` once and removes it */
export async function migrateFromLocalStorage(key: string, save: (value: unknown) => Promise<unknown>) {
  const stored = localStorage.getItem(key);
  if (stored === null) return;
  try {
    await save(JSON.parse(stored));
    localStorage.removeItem(key);
  } catch (error) {
    console.error(`failed to migrate ${key} from local storage:`, error);
  }
}
