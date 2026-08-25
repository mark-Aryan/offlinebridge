import { FileCheck2, Inbox } from "lucide-react";
import { formatBytes, formatRelativeTime } from "@/lib/utils";

export interface TransferLogEntry {
  name: string;
  size: number;
  timestamp: number;
  direction: "received" | "sent";
}

interface TransferLogProps {
  entries: TransferLogEntry[];
}

export function TransferLog({ entries }: TransferLogProps) {
  return (
    <div className="w-full max-w-md bg-card border border-border rounded-xl p-4">
      <h2 className="text-sm font-medium text-muted-foreground mb-3 flex items-center gap-2">
        <Inbox className="w-4 h-4" />
        Recent transfers
      </h2>

      {entries.length === 0 ? (
        <p className="text-sm text-muted-foreground/60 italic py-2">
          Nothing transferred yet — files will appear here as they arrive.
        </p>
      ) : (
        <ul className="space-y-1 max-h-64 overflow-y-auto -mx-1">
          {entries.map((entry, i) => (
            <li
              key={`${entry.name}-${entry.timestamp}-${i}`}
              className="flex items-center justify-between text-sm px-1 py-1.5 rounded-md hover:bg-muted/60 transition-colors"
            >
              <span className="flex items-center gap-2 truncate">
                <FileCheck2 className="w-4 h-4 text-success shrink-0" />
                <span className="truncate">{entry.name}</span>
              </span>
              <span className="flex items-center gap-2 text-muted-foreground shrink-0 ml-2 font-mono-data text-xs">
                {formatBytes(entry.size)}
                <span className="text-muted-foreground/50">
                  {formatRelativeTime(entry.timestamp)}
                </span>
              </span>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
