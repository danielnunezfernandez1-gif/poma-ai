import type { Config } from "tailwindcss";

export default {
  content: ["./index.html", "./src/**/*.{js,ts,jsx,tsx}"],
  theme: {
    extend: {
      colors: {
        obsidian: {
          950: "#050908",
          900: "#08100d",
          850: "#0c1612",
          800: "#111f1a",
          750: "#162721",
          700: "#1d312a",
        },
        forest: {
          900: "#0a2118",
          800: "#0f3325",
          700: "#154935",
          600: "#1b6347",
          500: "#227d5a",
        },
        emerald: {
          500: "#10b981",
          400: "#34d399",
          300: "#6ee7b7",
        },
        mist: {
          100: "#eef4f1",
          200: "#d5e2dc",
          300: "#aebfb7",
          400: "#859990",
          500: "#62776e",
          600: "#475951",
        },
      },
      fontFamily: {
        sans: [
          "Inter",
          "Segoe UI Variable",
          "Segoe UI",
          "system-ui",
          "-apple-system",
          "sans-serif",
        ],
        mono: [
          "JetBrains Mono",
          "Cascadia Code",
          "Consolas",
          "ui-monospace",
          "monospace",
        ],
      },
      fontSize: {
        "2xs": ["0.6875rem", { lineHeight: "1rem" }],
      },
      borderRadius: {
        panel: "0.75rem",
      },
    },
  },
  plugins: [],
} satisfies Config;
