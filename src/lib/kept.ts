// A part of what a page asks for at once (a `Promise.all`): one that fails keeps what it had, and the others come,
// rather than the page losing them all. An internal error is said by the dialog of every page (+layout.svelte); a
// view that has a line for its errors is given them (`said`).

/** `asked`, or `kept` if it fails: the error logged, and given to `said` if there is one. */
export function orKept<T>(asked: Promise<T>, kept: T, said?: (error: string) => void): Promise<T> {
  return asked.catch((error: unknown) => {
    console.error(error);
    said?.(String(error));
    return kept;
  });
}
