import { Check, Copy } from "lucide-react";
import React, { useState } from "react";

interface CodeBlockProps {
  language: string;
  code: string;
}

const KEYWORD_SET = new Set([
  "const", "let", "var", "function", "return", "if", "else", "for", "while", "async", "await",
  "import", "export", "from", "type", "interface", "struct", "enum", "fn", "pub", "impl", "match",
  "use", "mod", "mut", "def", "class", "try", "catch", "except", "true", "false", "null", "None",
  "SELECT", "FROM", "WHERE", "INSERT", "UPDATE", "DELETE", "CREATE", "TABLE",
]);

function highlightLine(line: string): React.ReactNode {
  // Comment fast-path
  const trimmed = line.trimStart();
  if (trimmed.startsWith("//") || trimmed.startsWith("#") || trimmed.startsWith("--")) {
    return <span className="text-mist-500 italic">{line}</span>;
  }

  const tokens = line.split(/(\s+|[(){}[\].,;:="']+)/);
  let inString = false;
  let quote = "";

  return tokens.map((tok, i) => {
    if (!tok) return null;
    if (!inString && (tok === '"' || tok === "'")) {
      inString = true;
      quote = tok;
      return (
        <span key={i} className="text-emerald-300">
          {tok}
        </span>
      );
    }
    if (inString) {
      if (tok === quote) {
        inString = false;
        quote = "";
      }
      return (
        <span key={i} className="text-emerald-300">
          {tok}
        </span>
      );
    }
    if (/^\d+(\.\d+)?$/.test(tok)) {
      return (
        <span key={i} className="text-amber-300">
          {tok}
        </span>
      );
    }
    if (KEYWORD_SET.has(tok)) {
      return (
        <span key={i} className="text-teal-300 font-medium">
          {tok}
        </span>
      );
    }
    return <span key={i}>{tok}</span>;
  });
}

function CodeBlock({ language, code }: CodeBlockProps) {
  const [copied, setCopied] = useState(false);

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(code);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1800);
    } catch {
      // Clipboard API unavailable
    }
  };

  return (
    <div className="my-2.5 overflow-hidden rounded-lg border border-emerald-500/15 bg-obsidian-950">
      <div className="flex items-center justify-between border-b border-emerald-500/10 bg-obsidian-900/90 px-3 py-1.5">
        <span className="font-mono text-2xs uppercase tracking-wider text-mist-400">
          {language || "código"}
        </span>
        <button
          type="button"
          onClick={() => void handleCopy()}
          className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-2xs text-mist-300 hover:bg-obsidian-800 hover:text-emerald-300 transition-colors"
        >
          {copied ? <Check className="h-3 w-3 text-emerald-400" /> : <Copy className="h-3 w-3" />}
          {copied ? "Copiado" : "Copiar"}
        </button>
      </div>
      <pre className="overflow-x-auto p-3 font-mono text-xs leading-relaxed text-mist-200">
        <code>
          {code.split("\n").map((line, i) => (
            <div key={i}>{highlightLine(line)}</div>
          ))}
        </code>
      </pre>
    </div>
  );
}

function renderInline(text: string): React.ReactNode[] {
  const parts = text.split(/(`[^`]+`|\*\*[^*]+\*\*)/g);
  return parts.map((part, idx) => {
    if (part.startsWith("`") && part.endsWith("`") && part.length > 2) {
      return (
        <code
          key={idx}
          className="rounded bg-obsidian-950 px-1.5 py-0.5 font-mono text-[0.85em] text-emerald-300 border border-emerald-500/15"
        >
          {part.slice(1, -1)}
        </code>
      );
    }
    if (part.startsWith("**") && part.endsWith("**") && part.length > 4) {
      return (
        <strong key={idx} className="font-semibold text-mist-100">
          {part.slice(2, -2)}
        </strong>
      );
    }
    return <React.Fragment key={idx}>{part}</React.Fragment>;
  });
}

/**
 * Zero-dependency, XSS-safe Markdown renderer built strictly with React nodes
 * (never uses dangerouslySetInnerHTML).
 */
export function MarkdownView({ content }: { content: string }) {
  const blocks: React.ReactNode[] = [];
  const fenceRegex = /```([\w+-]*)\n?([\s\S]*?)```/g;
  let lastIndex = 0;
  let match: RegExpExecArray | null;
  let keyCounter = 0;

  const pushTextBlock = (raw: string) => {
    const lines = raw.split("\n");
    let listItems: string[] = [];

    const flushList = () => {
      if (listItems.length > 0) {
        blocks.push(
          <ul key={`ul-${keyCounter++}`} className="my-1.5 ml-4 list-disc space-y-1 text-mist-200">
            {listItems.map((item, i) => (
              <li key={i}>{renderInline(item)}</li>
            ))}
          </ul>
        );
        listItems = [];
      }
    };

    for (const line of lines) {
      const trimmed = line.trim();
      if (!trimmed) {
        flushList();
        continue;
      }
      if (trimmed.startsWith("### ")) {
        flushList();
        blocks.push(
          <h4 key={`h4-${keyCounter++}`} className="mt-3 mb-1 text-sm font-semibold text-mist-100">
            {renderInline(trimmed.slice(4))}
          </h4>
        );
      } else if (trimmed.startsWith("## ")) {
        flushList();
        blocks.push(
          <h3 key={`h3-${keyCounter++}`} className="mt-3.5 mb-1.5 text-sm font-semibold text-emerald-300">
            {renderInline(trimmed.slice(3))}
          </h3>
        );
      } else if (trimmed.startsWith("# ")) {
        flushList();
        blocks.push(
          <h2 key={`h2-${keyCounter++}`} className="mt-3.5 mb-1.5 text-base font-semibold text-mist-100">
            {renderInline(trimmed.slice(2))}
          </h2>
        );
      } else if (/^[-*]\s+/.test(trimmed)) {
        listItems.push(trimmed.replace(/^[-*]\s+/, ""));
      } else if (/^\d+\.\s+/.test(trimmed)) {
        listItems.push(trimmed.replace(/^\d+\.\s+/, ""));
      } else {
        flushList();
        blocks.push(
          <p key={`p-${keyCounter++}`} className="my-1 leading-relaxed text-mist-200">
            {renderInline(trimmed)}
          </p>
        );
      }
    }
    flushList();
  };

  while ((match = fenceRegex.exec(content)) !== null) {
    if (match.index > lastIndex) {
      pushTextBlock(content.slice(lastIndex, match.index));
    }
    blocks.push(
      <CodeBlock
        key={`cb-${keyCounter++}`}
        language={match[1] ?? ""}
        code={(match[2] ?? "").replace(/\n$/, "")}
      />
    );
    lastIndex = fenceRegex.lastIndex;
  }

  if (lastIndex < content.length) {
    pushTextBlock(content.slice(lastIndex));
  }

  return <div className="text-sm break-words">{blocks}</div>;
}
