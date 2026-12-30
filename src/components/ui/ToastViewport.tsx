import { AnimatePresence, motion } from "framer-motion";
import { AlertTriangle, CheckCircle2, Info, X, XCircle } from "lucide-react";

export interface ToastItem {
  id: number;
  kind: "success" | "info" | "warning" | "error";
  title: string;
  detail?: string;
}

interface ToastViewportProps {
  toasts: ToastItem[];
  onDismiss: (id: number) => void;
}

export function ToastViewport({ toasts, onDismiss }: ToastViewportProps) {
  return (
    <div className="pointer-events-none fixed right-5 bottom-5 z-50 flex w-[340px] max-w-[calc(100vw-2rem)] flex-col gap-2.5">
      <AnimatePresence mode="popLayout">
        {toasts.map((t) => {
          const Icon =
            t.kind === "success"
              ? CheckCircle2
              : t.kind === "warning"
                ? AlertTriangle
                : t.kind === "error"
                  ? XCircle
                  : Info;

          const accent =
            t.kind === "success"
              ? "text-[#8ee8ca] border-[#8ee8ca]/28"
              : t.kind === "warning"
                ? "text-[#f3c16c] border-[#f3c16c]/28"
                : t.kind === "error"
                  ? "text-[#f07d87] border-[#f07d87]/32"
                  : "text-[#7ec2f8] border-[#7ec2f8]/28";

          return (
            <motion.div
              key={t.id}
              layout
              initial={{ opacity: 0, y: 18, scale: 0.94 }}
              animate={{ opacity: 1, y: 0, scale: 1 }}
              exit={{ opacity: 0, y: 10, scale: 0.94 }}
              transition={{ type: "spring", stiffness: 420, damping: 30 }}
              className={`pointer-events-auto flex items-start gap-3 rounded-xl border bg-[#131a25]/95 px-3.5 py-3 shadow-[0_16px_40px_-8px_rgba(0,0,0,0.65)] backdrop-blur-md ${accent}`}
            >
              <Icon className="mt-0.5 h-4 w-4 shrink-0" />
              <div className="min-w-0 flex-1">
                <div className="text-[13px] font-medium text-[#eaf2f7]">{t.title}</div>
                {t.detail && (
                  <div className="mt-0.5 whitespace-pre-line text-xs leading-relaxed text-[#98a9bd]">
                    {t.detail}
                  </div>
                )}
              </div>
              <button
                type="button"
                onClick={() => onDismiss(t.id)}
                className="rounded-md p-0.5 text-[#7a8ca0] transition-colors hover:bg-white/5 hover:text-[#eaf2f7] cursor-pointer"
                aria-label="关闭通知"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            </motion.div>
          );
        })}
      </AnimatePresence>
    </div>
  );
}
