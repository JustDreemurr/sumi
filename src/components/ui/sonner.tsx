import { Toaster as Sonner, type ToasterProps } from "sonner";

export function Toaster(props: ToasterProps) {
  return (
    <Sonner
      position="bottom-right"
      toastOptions={{
        classNames: {
          toast:
            "!rounded-lg !border !border-border !bg-popover !text-popover-foreground !shadow-lg",
          title: "!text-[13px] !font-medium !text-foreground",
          description: "!text-xs !text-muted-foreground whitespace-pre-line",
        },
      }}
      {...props}
    />
  );
}
