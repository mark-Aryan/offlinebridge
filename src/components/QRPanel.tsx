import { QRCodeSVG } from "qrcode.react";
import { Copy, Check } from "lucide-react";
import { useState, useCallback } from "react";

interface QRPanelProps {
  url: string;
}

export function QRPanel({ url }: QRPanelProps) {
  const [copied, setCopied] = useState(false);

  const copyUrl = useCallback(() => {
    navigator.clipboard.writeText(url);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  }, [url]);

  return (
    <div className="flex flex-col items-center gap-5">
      <div className="scan-frame">
        <span className="corner-tl" />
        <span className="corner-br" />
        <div className="bg-white p-5 rounded-xl">
          <QRCodeSVG value={url} size={216} level="M" />
        </div>
      </div>

      <div className="text-center space-y-1">
        <p className="text-xs uppercase tracking-wider text-muted-foreground">
          Point your iPhone camera here
        </p>
        <button
          onClick={copyUrl}
          className="flex items-center gap-2 text-sm font-mono-data text-muted-foreground hover:text-foreground transition-colors mx-auto"
        >
          {copied ? (
            <Check className="w-3.5 h-3.5 text-success" />
          ) : (
            <Copy className="w-3.5 h-3.5" />
          )}
          {url}
        </button>
      </div>
    </div>
  );
}
