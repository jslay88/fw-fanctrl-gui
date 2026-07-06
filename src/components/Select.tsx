import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

export interface SelectOption {
  value: string;
  label: string;
}

interface SelectProps {
  value: string;
  options: SelectOption[];
  onChange: (value: string) => void;
  ariaLabel: string;
  disabled?: boolean;
  /** Applied to the wrapper; use it for width constraints. */
  className?: string;
}

interface ListPosition {
  top: number;
  left: number;
  width: number;
}

/**
 * Custom dropdown replacing native `<select>`: the WebKitGTK option popup is
 * drawn by GTK and ignores page CSS entirely, so it can't follow the app
 * theme. This renders the list in-page instead.
 *
 * The list is portaled to `<body>` with a fixed position so it can't be
 * clipped or covered by cards (backdrop-blur creates stacking contexts).
 */
export function Select({
  value,
  options,
  onChange,
  ariaLabel,
  disabled = false,
  className = "",
}: SelectProps) {
  const [position, setPosition] = useState<ListPosition | null>(null);
  const [highlighted, setHighlighted] = useState(0);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const listRef = useRef<HTMLUListElement>(null);

  const open = position !== null;
  const selectedIndex = options.findIndex((option) => option.value === value);
  const selectedLabel = selectedIndex >= 0 ? options[selectedIndex].label : "";

  const openList = () => {
    const rect = triggerRef.current?.getBoundingClientRect();
    if (rect === undefined) return;
    setHighlighted(Math.max(selectedIndex, 0));
    setPosition({ top: rect.bottom + 4, left: rect.left, width: rect.width });
  };

  const close = () => {
    setPosition(null);
  };

  const pick = (index: number) => {
    close();
    if (index >= 0 && index < options.length) onChange(options[index].value);
  };

  useEffect(() => {
    if (!open) return;

    const onOutside = (event: MouseEvent) => {
      const target = event.target as Node;
      if (triggerRef.current?.contains(target) === true) return;
      if (listRef.current?.contains(target) === true) return;
      close();
    };
    // The page underneath moving would leave the fixed list stranded.
    const onScrollOrResize = () => {
      close();
    };

    document.addEventListener("mousedown", onOutside);
    window.addEventListener("scroll", onScrollOrResize, true);
    window.addEventListener("resize", onScrollOrResize);
    return () => {
      document.removeEventListener("mousedown", onOutside);
      window.removeEventListener("scroll", onScrollOrResize, true);
      window.removeEventListener("resize", onScrollOrResize);
    };
  }, [open]);

  const onKeyDown = (event: React.KeyboardEvent) => {
    if (event.key === "Escape") {
      close();
      return;
    }
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      if (open) pick(highlighted);
      else openList();
      return;
    }
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      if (!open) {
        openList();
        return;
      }
      const delta = event.key === "ArrowDown" ? 1 : -1;
      setHighlighted((index) => Math.min(Math.max(index + delta, 0), options.length - 1));
    }
  };

  return (
    <div className={`relative ${className}`}>
      <button
        ref={triggerRef}
        type="button"
        aria-label={ariaLabel}
        aria-haspopup="listbox"
        aria-expanded={open}
        disabled={disabled}
        className="select-trigger w-full text-left disabled:cursor-not-allowed disabled:opacity-60"
        onClick={() => {
          if (open) close();
          else openList();
        }}
        onKeyDown={onKeyDown}
      >
        {selectedLabel}
      </button>

      {open &&
        createPortal(
          <ul
            ref={listRef}
            role="listbox"
            aria-label={ariaLabel}
            style={{ top: position.top, left: position.left, minWidth: position.width }}
            className="fixed z-50 max-h-64 w-max overflow-y-auto rounded-md border border-zinc-300 bg-white py-1 shadow-lg dark:border-zinc-700 dark:bg-zinc-900"
          >
            {options.map((option, index) => (
              <li
                key={option.value}
                role="option"
                aria-selected={index === selectedIndex}
                className={`px-2 py-1 text-sm whitespace-nowrap ${
                  index === highlighted
                    ? "bg-accent-500 text-white"
                    : index === selectedIndex
                      ? "font-medium text-accent-600 dark:text-accent-400"
                      : ""
                }`}
                onMouseEnter={() => {
                  setHighlighted(index);
                }}
                onMouseDown={(event) => {
                  // Fires before the outside-click handler removes the list.
                  event.preventDefault();
                  pick(index);
                }}
              >
                {option.label}
              </li>
            ))}
          </ul>,
          document.body,
        )}
    </div>
  );
}
