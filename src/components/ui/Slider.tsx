import { useRef, useState } from "react";
import { motion } from "framer-motion";
import { clsx } from "clsx";

interface SliderProps {
  value: number;
  min: number;
  max: number;
  step?: number;
  onChange: (value: number) => void;
  ariaLabel?: string;
  className?: string;
}

export function Slider({
  value,
  min,
  max,
  step = 1,
  onChange,
  ariaLabel,
  className,
}: SliderProps) {
  const [dragging, setDragging] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);
  const pct = max > min ? Math.min(100, Math.max(0, ((value - min) / (max - min)) * 100)) : 0;

  return (
    <div className={clsx("relative flex h-6 items-center select-none", className)}>
      {/* Track */}
      <div className="relative h-1.5 w-full overflow-hidden rounded-full bg-[#222c3c]">
        <div
          className="h-full rounded-full bg-gradient-to-r from-[#4fb596] via-[#7ee4c4] to-[#b5fae3] transition-[width] duration-75"
          style={{ width: `${pct}%` }}
        />
      </div>

      {/* Glowing Thumb */}
      <motion.div
        animate={{
          scale: dragging ? 1.24 : 1,
          boxShadow: dragging
            ? "0 0 0 5px rgba(142,232,202,0.22), 0 0 14px rgba(142,232,202,0.65)"
            : "0 2px 8px rgba(0,0,0,0.45)",
        }}
        transition={{ type: "spring", stiffness: 520, damping: 28 }}
        className="pointer-events-none absolute top-1/2 h-4 w-4 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-[#0e151d] bg-[#d3fff0]"
        style={{ left: `${pct}%` }}
      />

      {/* Native accessible range overlay */}
      <input
        ref={inputRef}
        type="range"
        aria-label={ariaLabel}
        min={min}
        max={max}
        step={step}
        value={value}
        onPointerDown={() => setDragging(true)}
        onPointerUp={() => setDragging(false)}
        onPointerCancel={() => setDragging(false)}
        onBlur={() => setDragging(false)}
        onChange={(e) => onChange(Number(e.target.value))}
        className="absolute inset-0 h-full w-full cursor-pointer opacity-0"
      />
    </div>
  );
}
