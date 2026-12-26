export type CatalogCategory =
  | "Conversación"
  | "Programación"
  | "Razonamiento"
  | "Visión"
  | "Ligero / Rápido";

export interface CatalogModel {
  tag: string;
  name: string;
  category: CatalogCategory;
  description: string;
  sizeGb: number;
  minRamGb: number;
  recommendedVramGb: number;
  tier: 1 | 2 | 3 | 4 | 5;
  params: string;
}

export const CATALOG_CATEGORIES: CatalogCategory[] = [
  "Ligero / Rápido",
  "Conversación",
  "Programación",
  "Razonamiento",
  "Visión",
];

/**
 * Curated official Ollama models sorted from lightest to most demanding within each category.
 * Users can also type ANY custom Ollama model tag in the search bar to install it directly.
 */
export const OLLAMA_CATALOG: CatalogModel[] = [
  // Ligero / Rápido (sorted by demand)
  {
    tag: "smollm2:1.7b",
    name: "SmolLM2 1.7B",
    category: "Ligero / Rápido",
    description: "Ultraligero y rapidísimo para equipos con poca RAM o uso diario básico.",
    sizeGb: 1.8,
    minRamGb: 4,
    recommendedVramGb: 2,
    tier: 1,
    params: "1.7B",
  },
  {
    tag: "qwen2.5:3b",
    name: "Qwen 2.5 3B",
    category: "Ligero / Rápido",
    description: "Muy buen español y respuestas rápidas con consumo reducido.",
    sizeGb: 1.9,
    minRamGb: 6,
    recommendedVramGb: 3,
    tier: 1,
    params: "3B",
  },
  {
    tag: "phi4-mini:3.8b",
    name: "Phi-4 Mini 3.8B",
    category: "Ligero / Rápido",
    description: "Modelo compacto de Microsoft con excelente lógica y seguimiento de instrucciones.",
    sizeGb: 2.5,
    minRamGb: 8,
    recommendedVramGb: 4,
    tier: 2,
    params: "3.8B",
  },
  {
    tag: "mistral:7b",
    name: "Mistral 7B",
    category: "Ligero / Rápido",
    description: "Clásico todoterreno equilibrado en velocidad y redacción.",
    sizeGb: 4.1,
    minRamGb: 8,
    recommendedVramGb: 6,
    tier: 2,
    params: "7B",
  },

  // Conversación (sorted by capability & demand)
  {
    tag: "llama3.2:1b",
    name: "Llama 3.2 1B",
    category: "Conversación",
    description: "Ultra rápido para resúmenes cortos y chat instantáneo en cualquier PC.",
    sizeGb: 1.3,
    minRamGb: 4,
    recommendedVramGb: 2,
    tier: 1,
    params: "1B",
  },
  {
    tag: "llama3.2:3b",
    name: "Llama 3.2 3B",
    category: "Conversación",
    description: "Excelente equilibrio entre fluidez y calidad conversacional.",
    sizeGb: 2.0,
    minRamGb: 6,
    recommendedVramGb: 3,
    tier: 1,
    params: "3B",
  },
  {
    tag: "gemma3:4b",
    name: "Gemma 3 4B",
    category: "Conversación",
    description: "Modelo moderno de Google con gran calidad en español y bajo consumo.",
    sizeGb: 3.3,
    minRamGb: 8,
    recommendedVramGb: 4,
    tier: 2,
    params: "4B",
  },
  {
    tag: "llama3.1:8b",
    name: "Llama 3.1 8B",
    category: "Conversación",
    description: "Estándar versátil de Meta para chat general, redacción y tareas complejas.",
    sizeGb: 4.9,
    minRamGb: 12,
    recommendedVramGb: 6,
    tier: 2,
    params: "8B",
  },
  {
    tag: "qwen3:8b",
    name: "Qwen 3 8B",
    category: "Conversación",
    description: "Última generación multilingüe con gran precisión en español y razonamiento.",
    sizeGb: 5.2,
    minRamGb: 12,
    recommendedVramGb: 6,
    tier: 3,
    params: "8B",
  },
  {
    tag: "gemma3:12b",
    name: "Gemma 3 12B",
    category: "Conversación",
    description: "Alta calidad conversacional y comprensión profunda (requiere GPU media-alta).",
    sizeGb: 8.1,
    minRamGb: 16,
    recommendedVramGb: 10,
    tier: 3,
    params: "12B",
  },
  {
    tag: "gemma3:27b",
    name: "Gemma 3 27B",
    category: "Conversación",
    description: "Nivel avanzado para equipos potentes con 24+ GB de VRAM o 32+ GB de RAM.",
    sizeGb: 17.0,
    minRamGb: 32,
    recommendedVramGb: 20,
    tier: 4,
    params: "27B",
  },
  {
    tag: "llama3.3:70b",
    name: "Llama 3.3 70B",
    category: "Conversación",
    description: "Máxima capacidad local. Solo recomendado para estaciones de trabajo con 64 GB RAM / 48 GB VRAM.",
    sizeGb: 43.0,
    minRamGb: 64,
    recommendedVramGb: 48,
    tier: 5,
    params: "70B",
  },

  // Programación (sorted by capability & demand)
  {
    tag: "qwen2.5-coder:1.5b",
    name: "Qwen 2.5 Coder 1.5B",
    category: "Programación",
    description: "Asistente de código ligero ideal para autocompletado y scripts rápidos.",
    sizeGb: 1.0,
    minRamGb: 4,
    recommendedVramGb: 2,
    tier: 1,
    params: "1.5B",
  },
  {
    tag: "qwen2.5-coder:7b",
    name: "Qwen 2.5 Coder 7B",
    category: "Programación",
    description: "Referente en programación local para Python, TypeScript, Rust, C++ y más.",
    sizeGb: 4.7,
    minRamGb: 12,
    recommendedVramGb: 6,
    tier: 2,
    params: "7B",
  },
  {
    tag: "qwen2.5-coder:14b",
    name: "Qwen 2.5 Coder 14B",
    category: "Programación",
    description: "Refactorización avanzada, depuración y arquitectura de proyectos.",
    sizeGb: 9.0,
    minRamGb: 16,
    recommendedVramGb: 12,
    tier: 3,
    params: "14B",
  },
  {
    tag: "deepseek-coder-v2:16b",
    name: "DeepSeek Coder V2 16B",
    category: "Programación",
    description: "Arquitectura MoE muy fuerte en múltiples lenguajes de programación.",
    sizeGb: 8.9,
    minRamGb: 16,
    recommendedVramGb: 12,
    tier: 3,
    params: "16B",
  },
  {
    tag: "qwen2.5-coder:32b",
    name: "Qwen 2.5 Coder 32B",
    category: "Programación",
    description: "Nivel profesional en código local. Exigente en VRAM y RAM.",
    sizeGb: 20.0,
    minRamGb: 32,
    recommendedVramGb: 24,
    tier: 4,
    params: "32B",
  },

  // Razonamiento (sorted by capability & demand)
  {
    tag: "deepseek-r1:1.5b",
    name: "DeepSeek-R1 1.5B",
    category: "Razonamiento",
    description: "Cadena de pensamiento ligera para equipos básicos.",
    sizeGb: 1.1,
    minRamGb: 4,
    recommendedVramGb: 2,
    tier: 1,
    params: "1.5B",
  },
  {
    tag: "deepseek-r1:7b",
    name: "DeepSeek-R1 7B",
    category: "Razonamiento",
    description: "Buen razonamiento paso a paso en matemáticas y lógica.",
    sizeGb: 4.7,
    minRamGb: 12,
    recommendedVramGb: 6,
    tier: 2,
    params: "7B",
  },
  {
    tag: "deepseek-r1:8b",
    name: "DeepSeek-R1 8B",
    category: "Razonamiento",
    description: "Equilibrio sobresaliente entre razonamiento profundo y velocidad.",
    sizeGb: 4.9,
    minRamGb: 12,
    recommendedVramGb: 6,
    tier: 2,
    params: "8B",
  },
  {
    tag: "deepseek-r1:14b",
    name: "DeepSeek-R1 14B",
    category: "Razonamiento",
    description: "Razonamiento muy sólido para problemas complejos de ingeniería y análisis.",
    sizeGb: 9.0,
    minRamGb: 16,
    recommendedVramGb: 12,
    tier: 3,
    params: "14B",
  },
  {
    tag: "deepseek-r1:32b",
    name: "DeepSeek-R1 32B",
    category: "Razonamiento",
    description: "Razonamiento de altísimo nivel; requiere 24 GB VRAM o 32+ GB RAM.",
    sizeGb: 20.0,
    minRamGb: 32,
    recommendedVramGb: 24,
    tier: 4,
    params: "32B",
  },
  {
    tag: "qwq:32b",
    name: "QwQ 32B",
    category: "Razonamiento",
    description: "Especialista en razonamiento avanzado de Qwen. Muy exigente.",
    sizeGb: 20.0,
    minRamGb: 32,
    recommendedVramGb: 24,
    tier: 4,
    params: "32B",
  },

  // Visión (sorted by capability & demand)
  {
    tag: "moondream:1.8b",
    name: "Moondream 1.8B",
    category: "Visión",
    description: "Modelo visual ultraligero para describir imágenes rápidamente.",
    sizeGb: 1.7,
    minRamGb: 4,
    recommendedVramGb: 2,
    tier: 1,
    params: "1.8B",
  },
  {
    tag: "qwen2.5vl:7b",
    name: "Qwen 2.5 VL 7B",
    category: "Visión",
    description: "Excelente OCR, lectura de capturas, gráficos y documentos visuales.",
    sizeGb: 6.0,
    minRamGb: 12,
    recommendedVramGb: 8,
    tier: 3,
    params: "7B",
  },
  {
    tag: "llama3.2-vision:11b",
    name: "Llama 3.2 Vision 11B",
    category: "Visión",
    description: "Comprensión visual de alta precisión de Meta.",
    sizeGb: 7.9,
    minRamGb: 16,
    recommendedVramGb: 10,
    tier: 3,
    params: "11B",
  },
  {
    tag: "llava:13b",
    name: "LLaVA 13B",
    category: "Visión",
    description: "Análisis detallado de imágenes; requiere buena GPU o 16+ GB RAM.",
    sizeGb: 8.0,
    minRamGb: 16,
    recommendedVramGb: 12,
    tier: 3,
    params: "13B",
  },
];

export interface HardwareFitResult {
  level: "ideal" | "tight" | "insufficient";
  reasons: string[];
}

export function evaluateModelFit(
  model: { sizeGb: number; minRamGb: number; recommendedVramGb: number },
  ramTotalGb: number | null,
  vramTotalGb: number | null
): HardwareFitResult {
  const reasons: string[] = [];

  if (ramTotalGb !== null && ramTotalGb > 0) {
    if (ramTotalGb < model.minRamGb * 0.85) {
      reasons.push(
        `Memoria RAM insuficiente: requiere ~${model.minRamGb} GB de RAM y tu equipo tiene ${ramTotalGb.toFixed(1)} GB.`
      );
    } else if (ramTotalGb < model.minRamGb) {
      reasons.push(
        `Memoria RAM justa: se recomiendan ${model.minRamGb} GB y tu equipo tiene ${ramTotalGb.toFixed(1)} GB.`
      );
    }
  }

  if (vramTotalGb !== null && vramTotalGb > 0) {
    if (vramTotalGb < model.recommendedVramGb * 0.75) {
      reasons.push(
        `VRAM de GPU limitada: se recomiendan ~${model.recommendedVramGb} GB de VRAM y tu GPU tiene ${vramTotalGb.toFixed(1)} GB (parte del modelo irá en CPU y será más lento).`
      );
    }
  } else if (model.recommendedVramGb >= 10) {
    reasons.push(
      `Sin GPU dedicada detectada con suficiente VRAM (~${model.recommendedVramGb} GB recomendados): se ejecutará en CPU y será lento.`
    );
  }

  if (
    (ramTotalGb !== null && ramTotalGb < model.minRamGb * 0.85) ||
    (vramTotalGb !== null && vramTotalGb > 0 && model.recommendedVramGb >= 16 && vramTotalGb < model.recommendedVramGb * 0.65) ||
    (ramTotalGb !== null && model.sizeGb > ramTotalGb * 0.75)
  ) {
    return { level: "insufficient", reasons };
  }

  if (reasons.length > 0) {
    return { level: "tight", reasons };
  }

  return { level: "ideal", reasons: [] };
}

export function getRecommendedModels(
  ramTotalGb: number | null,
  vramTotalGb: number | null
): CatalogModel[] {
  const categories: CatalogCategory[] = ["Conversación", "Programación", "Razonamiento", "Visión"];
  const picks: CatalogModel[] = [];

  for (const cat of categories) {
    const candidates = OLLAMA_CATALOG.filter((m) => m.category === cat);
    // Pick the strongest model that still fits "ideal" (or fall back to the lightest one)
    const ideal = candidates.filter(
      (m) => evaluateModelFit(m, ramTotalGb, vramTotalGb).level === "ideal"
    );
    if (ideal.length > 0) {
      picks.push(ideal[ideal.length - 1]);
    } else if (candidates.length > 0) {
      picks.push(candidates[0]);
    }
  }
  return picks;
}
