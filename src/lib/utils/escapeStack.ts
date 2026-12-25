type EscapeHandler = () => void;

const handlers: EscapeHandler[] = [];

/** runs `handler` on escape while it is the newest one registered. returns a function that removes it */
export function pushEscapeHandler(handler: EscapeHandler): () => void {
  handlers.push(handler);
  return () => {
    const index = handlers.lastIndexOf(handler);
    if (index >= 0) handlers.splice(index, 1);
  };
}

/** false when nothing was waiting for escape */
export function runTopEscapeHandler(): boolean {
  const handler = handlers.at(-1);
  handler?.();
  return handler !== undefined;
}
