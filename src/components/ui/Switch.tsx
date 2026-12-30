import { motion } from "framer-motion";
import { clsx } from "clsx";

interface SwitchProps {
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  ariaLabel?: string;
  size?: "sm" | "md";
}

export function Switch({
  checked,
  onChange,
  disabled,
  ariaLabel,
  size = "md",
}: SwitchProps) {
  const isSm = size === "sm";
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={ariaLabel}
      disabled={disabled}
      onClick={(e) => {
        e.stopPropagation();
        if (!disabled) onChange(!checked);
      }}
      className={clsx(
        "relative inline-flex shrink-0 items-center rounded-full border transition-colors duration-200 cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed",
        isSm ? "h-5 w-9 p-0.5" : "h-6 w-11 p-0.5",
        checked
          ? "bg-[#7ce2c1]/28 border-[#8ee8ca]/55 shadow-[0_0_14px_-2px_rgba(142,232,202,0.45)]"
          : "bg-[#1a2230] border-white/12 hover:border-white/22"
      )}
    >
      <motion.span
        layout
        transition={{ type: "spring", stiffness: 560, damping: 32 }}
        className={clsx(
          "block rounded-full shadow-sm",
          isSm ? "h-3.5 w-3.5" : "h-4.5 w-4.5",
          checked
            ? "ml-auto bg-[#aef6dd] shadow-[0_0_10px_rgba(142,232,202,0.75)]"
            : "ml-0 bg-[#7a8ba0]"
        )}
      />
    </button>
  );
}
