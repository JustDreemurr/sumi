import { useState } from "react";
import { Camera, FolderOpen } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog, DialogClose, DialogContent, DialogDescription, DialogTitle, DialogTrigger,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { pickDirectory } from "@/lib/tauri";

export interface ScreenshotOptions {
  directory: string;
  template: string;
  onSave: (directory: string, template: string) => void;
}

const DEFAULT_TEMPLATE = "%PN:20%";
const DEFAULT_DIRECTORY = "系统图片目录 / Screenshots";

function validTemplate(value: string) {
  const literal = value.replace(/\\%|%(?:[YymDHMS]|MS|(?:PN|WT)(?::[1-9]\d{0,2})?)%/g, "x");
  return !/[<>:"/\\|?*%]/.test(literal) && !/^[. ]+$/.test(value);
}

export function ScreenshotSettings({ directory, template, onSave }: ScreenshotOptions) {
  const [open, setOpen] = useState(false);
  const [folder, setFolder] = useState(directory);
  const [pattern, setPattern] = useState(template);
  const valid = validTemplate(pattern.trim());

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (next) {
          setFolder(directory);
          setPattern(template);
        }
        setOpen(next);
      }}
    >
      <DialogTrigger asChild>
        <Button variant="outline" className="w-full justify-between gap-2 px-3">
          <span className="flex items-center gap-2">
            <Camera className="size-3.5 text-muted-foreground" />
            游戏内截图
          </span>
          <kbd className="text-xs text-muted-foreground">Alt + Shift + S</kbd>
        </Button>
      </DialogTrigger>
      <DialogContent className="max-h-[90vh] w-[min(440px,94vw)] space-y-5 overflow-y-auto p-6">
        <div className="space-y-2 pr-5">
          <DialogTitle>游戏内截图</DialogTitle>
          <DialogDescription className="leading-5">
            按 Alt + Shift + S 或 F6 保存滤镜输出的原尺寸 PNG。截图不含状态栏、分屏线和窗口黑边。
          </DialogDescription>
        </div>
        <div className="space-y-2">
          <Label htmlFor="screenshot-folder">保存位置</Label>
          <Button
            id="screenshot-folder"
            className="w-full justify-start"
            title={folder || DEFAULT_DIRECTORY}
            onClick={async () => {
              const path = await pickDirectory("选择截图保存目录");
              if (path) setFolder(path);
            }}
          >
            <FolderOpen className="size-4 text-muted-foreground" />
            <span className="truncate">{folder || DEFAULT_DIRECTORY}</span>
          </Button>
        </div>
        <div className="space-y-2">
          <Label htmlFor="screenshot-name">文件名模板</Label>
          <Input
            id="screenshot-name"
            value={pattern}
            onChange={(event) => setPattern(event.target.value)}
            placeholder={DEFAULT_TEMPLATE}
            maxLength={180}
            aria-invalid={!valid}
            aria-describedby="screenshot-hint"
            className="font-mono aria-invalid:border-destructive"
          />
          <p id="screenshot-hint" className="text-xs leading-5 text-muted-foreground">
            {valid ? (
              <>%PN:20% 取进程名前 20 个字符，%WT% 取窗口标题。<br />
                可追加 -%Y%%m%%D%-%H%%M%%S% 记录时间。重名时自动编号。</>
            ) : (
              <span role="alert" className="text-destructive">请检查占位符，文件名中不能包含路径。</span>
            )}
          </p>
        </div>
        <div className="flex items-center gap-2">
          <Button variant="ghost" className="mr-auto" onClick={() => {
            setFolder("");
            setPattern(DEFAULT_TEMPLATE);
          }}>
            恢复默认
          </Button>
          <DialogClose asChild><Button>取消</Button></DialogClose>
          <Button variant="default" disabled={!valid} onClick={() => {
            onSave(folder, pattern.trim() || DEFAULT_TEMPLATE);
            setOpen(false);
          }}>
            保存
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
