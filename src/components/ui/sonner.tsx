import { Toaster as Sonner, type ToasterProps } from "sonner";

export function Toaster(props: ToasterProps) {
  return (
    <Sonner
      theme="dark"
      position="bottom-right"
      toastOptions={{
        classNames: {
          toast:
            "!rounded-xl !border !border-primary/25 !bg-[#121924]/95 !text-[#eaf2f7] !shadow-[0_18px_42px_-10px_rgba(0,0,0,0.75)] backdrop-blur-xl",
          title: "!text-[13px] !font-medium !text-[#eaf2f7]",
          description: "!text-xs !text-[#94a8bd] whitespace-pre-line",
          success: "!border-[#8ee8ca]/32",
          warning: "!border-[#f3c16c]/32",
          error: "!border-[#f07d87]/35",
          info: "!border-[#7ec2f8]/30",
        },
      }}
      {...props}
    />
  );
}
