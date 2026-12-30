import * as React from "react";
import { Slot } from "@radix-ui/react-slot";
import { cva, type VariantProps } from "class-variance-authority";
import { cn } from "@/lib/utils";

const buttonVariants = cva(
  "relative inline-flex items-center justify-center gap-2 whitespace-nowrap rounded-lg text-[13px] font-medium transition-all duration-150 outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:pointer-events-none disabled:opacity-45 cursor-pointer active:scale-[0.98] [&_svg]:pointer-events-none [&_svg]:shrink-0",
  {
    variants: {
      variant: {
        default:
          "btn-sheen overflow-hidden bg-gradient-to-b from-[#9ef0d4] to-[#74d7b7] text-primary-foreground font-semibold shadow-[0_8px_24px_-6px_rgba(125,228,195,0.45),inset_0_1px_0_rgba(255,255,255,0.45)] hover:from-[#b4f7df] hover:to-[#84e2c3] hover:-translate-y-[1px]",
        destructive:
          "bg-destructive/14 text-[#f8a6ad] border border-destructive/30 hover:bg-destructive/24 hover:text-[#ffd3d7]",
        outline:
          "border border-border bg-secondary/75 text-secondary-foreground shadow-[inset_0_1px_0_rgba(255,255,255,0.04)] hover:bg-secondary hover:border-primary/35 hover:text-foreground",
        secondary:
          "bg-secondary/90 text-secondary-foreground border border-border hover:bg-accent hover:border-primary/30 hover:text-accent-foreground",
        ghost: "text-muted-foreground hover:bg-white/[0.06] hover:text-foreground",
        link: "text-primary underline-offset-4 hover:underline",
      },
      size: {
        default: "h-9 px-3.5 py-2",
        sm: "h-8 rounded-lg px-2.5 text-xs",
        lg: "h-12 rounded-xl px-5 text-[15px]",
        icon: "h-8 w-8 rounded-lg",
      },
    },
    defaultVariants: {
      variant: "outline",
      size: "default",
    },
  }
);

export interface ButtonProps
  extends React.ButtonHTMLAttributes<HTMLButtonElement>,
    VariantProps<typeof buttonVariants> {
  asChild?: boolean;
}

const Button = React.forwardRef<HTMLButtonElement, ButtonProps>(
  ({ className, variant, size, asChild = false, ...props }, ref) => {
    const Comp = asChild ? Slot : "button";
    return (
      <Comp
        className={cn(buttonVariants({ variant, size, className }))}
        ref={ref}
        {...props}
      />
    );
  }
);
Button.displayName = "Button";

export { Button, buttonVariants };
