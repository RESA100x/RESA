import { Info } from './icons';
import { useId, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';

type Props = {
  text: string;
  label?: string;
};

/**
 * The small "i" beside a field label. The bubble is portalled to the body and
 * positioned from the button's viewport rect, so a dialog's overflow or the
 * next field can never clip it.
 */
export function InfoHint({ text, label }: Props) {
  const id = useId();
  const buttonRef = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  const [place, setPlace] = useState<{ top: number; left: number; width: number; above: boolean } | null>(null);

  useLayoutEffect(() => {
    if (!open) return;
    const rect = buttonRef.current?.getBoundingClientRect();
    if (!rect) return;
    const width = Math.min(260, window.innerWidth - 24);
    const left = Math.min(Math.max(12, rect.left + rect.width / 2 - width / 2), window.innerWidth - width - 12);
    const above = rect.top > 140;
    setPlace({ top: above ? rect.top - 8 : rect.bottom + 8, left, width, above });
  }, [open]);

  return (
    <>
      <button
        ref={buttonRef}
        type="button"
        className="info-hint"
        aria-label={label ?? text}
        aria-describedby={open ? id : undefined}
        onMouseEnter={() => setOpen(true)}
        onMouseLeave={() => setOpen(false)}
        onFocus={() => setOpen(true)}
        onBlur={() => setOpen(false)}
        onClick={(event) => {
          event.preventDefault();
          event.stopPropagation();
          setOpen((current) => !current);
        }}
      >
        <Info size={15} aria-hidden="true" />
      </button>
      {open && place
        ? createPortal(
            <span
              id={id}
              role="tooltip"
              className={`info-hint__bubble${place.above ? ' is-above' : ' is-below'}`}
              style={{
                top: place.top,
                left: place.left,
                width: place.width,
                transform: place.above ? 'translateY(-100%)' : undefined
              }}
            >
              {text}
            </span>,
            document.body
          )
        : null}
    </>
  );
}