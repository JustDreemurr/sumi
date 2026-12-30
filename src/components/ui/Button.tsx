import { motion } from "framer-motion";
import { clsx } from "clsx";
import type { ReactNode } from "react";

interface ButtonProps {
  children: ReactNode;
  variant?: "primary" | "secondary" | "ghost" | "danger";
  size?: "sm" | "md" | "lg";
  className?: string;
  disabled?: boolean;
  onClick?: () => void;
  title?: string;
  type?: "button" | "submit";
}

export function Button({
  children,
  variant = "secondary",
  size = "md",
  className,
  disabled,
  onClick,
  title,
  type = "button",
}: ButtonProps) {
  return (
    <motion.button
      type={type}
      title={title}
      disabled={disabled}
      onClick={onClick}
      whileHover={disabled ? undefined : { y: -1 }}
      whileTap={disabled ? undefined : { scale: 0.975, y: 0 }}
      transition={{ type: "spring", stiffness: 520, damping: 32 }}
      className={clsx(
        "relative inline-flex items-center justify-center gap-2 overflow-hidden font-medium transition-colors duration-150 cursor-pointer disabled:opacity-45 disabled:cursor-not-allowed",
        {
          "btn-sheen bg-gradient-to-b from-[#9ef0d4] to-[#74d7b7] text-[#0b231b] font-semibold shadow-[0_8px_24px_-6px_rgba(125,228,195,0.48),inset_0_1px_0_rgba(255,255,255,0.45)] hover:from-[#b4f7df] hover:to-[#84e2c3]":
            variant === "primary",
          "bg-[#1c2432]/90 text-[#e4eef6] border border-[#9ac8bc]/16 hover:bg-[#242f40] hover:border-[#8ee8ca]/32 shadow-[inset_0_1px_0_rgba(255,255,255,0.04)]":
            variant === "secondary",
          "bg-transparent text-[#9eb0c4] hover:text-[#eaf2f7] hover:bg-white/[0.05]":
            variant === "ghost",
          "bg-[#f07d87]/12 text-[#f6a5ac] border border-[#f07d87]/28 hover:bg-[#f07d87]/22 hover:text-[#ffd1d5]":
            variant === "danger",
        },
        {
          "h-8 px-3 text-xs rounded-lg": size === "sm",
          "h-9 px-3.5 text-[13px] rounded-lg": size === "md",
          "h-12 px-5 text-sm rounded-xl": size === "lg",
        },
        className
      )}
    >
      {children}
    </motion.button>
  );
}
