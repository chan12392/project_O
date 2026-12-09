import { useCallback, useEffect, useRef, useState, type KeyboardEvent as ReactKeyboardEvent, type RefObject } from "react";

/** Closes a popover on Escape or a press outside it, then returns focus to its opener. */
export function useDismiss(ref: RefObject<HTMLElement | null>, open: boolean, close: () => void, opener?: RefObject<HTMLElement | null>) {
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      close();
      opener?.current?.focus();
    };
    const onPointer = (e: PointerEvent) => {
      const target = e.target as Node;
      if (!ref.current?.contains(target) && !opener?.current?.contains(target)) close();
    };
    document.addEventListener("keydown", onKey);
    document.addEventListener("pointerdown", onPointer);
    return () => {
      document.removeEventListener("keydown", onKey);
      document.removeEventListener("pointerdown", onPointer);
    };
  }, [open, close, ref, opener]);
}

/** A dropdown's open state with its panel and opener refs, dismissed as `useDismiss` describes. */
export function usePopover() {
  const [open, setOpen] = useState(false);
  const panel = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const close = useCallback(() => setOpen(false), []);
  useDismiss(panel, open, close, button);
  return { open, setOpen, close, panel, button };
}

/** A composer's Enter key: Enter sends, Shift+Enter keeps the default line break, Ctrl+Enter inserts one.
 * Keys pressed while an IME is composing are left alone. */
export function composerKey(event: ReactKeyboardEvent<HTMLTextAreaElement>, setValue: (value: string) => void, send: () => void) {
  if (event.key !== "Enter" || event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229) return;
  if (event.ctrlKey && !event.altKey && !event.metaKey) {
    event.preventDefault();
    const input = event.currentTarget;
    input.setRangeText("\n", input.selectionStart, input.selectionEnd, "end");
    setValue(input.value);
  } else if (!event.shiftKey && !event.ctrlKey && !event.altKey && !event.metaKey) {
    event.preventDefault();
    if (!event.repeat) send();
  }
}
