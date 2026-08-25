import { Wifi, WifiOff } from "lucide-react";
import { cn } from "@/lib/utils";

interface StatusBadgeProps {
  connected: boolean;
  peerCount?: number;
}

export function StatusBadge({ connected, peerCount = 0 }: StatusBadgeProps) {
  return (
    <div
      className={cn(
        "flex items-center gap-2 px-3.5 py-1.5 rounded-full border text-sm font-medium",
        connected
          ? "border-success/30 bg-success/10 text-success"
          : "border-border bg-muted text-muted-foreground"
      )}
    >
      <span className="relative flex h-2 w-2">
        {connected && (
          <span className="absolute inline-flex h-full w-full rounded-full bg-success animate-pulse-ring" />
        )}
        <span
          className={cn(
            "relative inline-flex h-2 w-2 rounded-full",
            connected ? "bg-success" : "bg-muted-foreground/50"
          )}
        />
      </span>
      {connected ? (
        <>
          <Wifi className="w-3.5 h-3.5" />
          Server live{peerCount > 0 ? ` · ${peerCount} transferred` : ""}
        </>
      ) : (
        <>
          <WifiOff className="w-3.5 h-3.5" />
          Starting local server…
        </>
      )}
    </div>
  );
}
