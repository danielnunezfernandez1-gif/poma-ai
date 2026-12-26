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
 * Users can also search any custom Ollama model tag (or query the live Ollama library online).
 */
export const OLLAMA_CATALOG: CatalogModel[] = [
  // Ligero / Rápido (incluye modelos ultraligeros y embeddings)
  {
    tag: "qwen2.5:0.5b",
    name: "Qwen 2.5 0.5B",
    category: "Ligero / Rápido",
    description: "El más compacto de Qwen 2.5; ideal para pruebas instantáneas o equipos muy limitados.",
    sizeGb: 0.4,
    minRamGb: 2,
    recommendedVramGb: 1,
    tier: 1,
    params: "0.5B",
  },
  {
    tag: "qwen3:0.6b",
    name: "Qwen 3 0.6B",
    category: "Ligero / Rápido",
    description: "Qwen 3 ultraligero con gran velocidad y buen soporte multilingüe.",
    sizeGb: 0.5,
    minRamGb: 2,
    recommendedVramGb: 1,
    tier: 1,
    params: "0.6B",
  },
  {
    tag: "nomic-embed-text:latest",
    name: "Nomic Embed Text",
    category: "Ligero / Rápido",
    description: "Modelo ligero de embeddings para búsqueda semántica y clasificación de documentos.",
    sizeGb: 0.3,
    minRamGb: 2,
    recommendedVramGb: 1,
    tier: 1,
    params: "137M",
  },
  {
    tag: "gemma3:1b",
    name: "Gemma 3 1B",
    category: "Ligero / Rápido",
    description: "Compacto y ágil de Google para respuestas directas en cualquier PC.",
    sizeGb: 0.8,
    minRamGb: 4,
    recommendedVramGb: 2,
    tier: 1,
    params: "1B",
  },
  {
    tag: "qwen2.5:1.5b",
    name: "Qwen 2.5 1.5B",
    category: "Ligero / Rápido",
    description: "Buen español y muy bajo consumo de memoria RAM.",
    sizeGb: 1.0,
    minRamGb: 4,
    recommendedVramGb: 2,
    tier: 1,
    params: "1.5B",
  },
  {
    tag: "bge-m3:latest",
    name: "BGE-M3 Embeddings",
    category: "Ligero / Rápido",
    description: "Embeddings multilingües de alta precisión (español incluido) para indexado local.",
    sizeGb: 1.2,
    minRamGb: 4,
    recommendedVramGb: 2,
    tier: 1,
    params: "568M",
  },
  {
    tag: "qwen3:1.7b",
    name: "Qwen 3 1.7B",
    category: "Ligero / Rápido",
    description: "Qwen 3 compacto y rápido; excelente opción diaria para portátiles ligeros.",
    sizeGb: 1.4,
    minRamGb: 4,
    recommendedVramGb: 2,
    tier: 1,
    params: "1.7B",
  },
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
    tag: "qwen3:4b",
    name: "Qwen 3 4B",
    category: "Conversación",
    description: "Excelente equilibrio entre velocidad, español natural, herramientas y razonamiento en PCs de gama media.",
    sizeGb: 2.6,
    minRamGb: 8,
    recommendedVramGb: 4,
    tier: 2,
    params: "4B",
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
    tag: "qwen2.5:7b",
    name: "Qwen 2.5 7B",
    category: "Conversación",
    description: "Muy estable en español, resúmenes largos y uso de herramientas.",
    sizeGb: 4.7,
    minRamGb: 12,
    recommendedVramGb: 6,
    tier: 2,
    params: "7B",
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
    tag: "granite3.3:8b",
    name: "Granite 3.3 8B",
    category: "Conversación",
    description: "Modelo empresarial de IBM optimizado para instrucciones y uso de herramientas.",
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
    description: "Última generación multilingüe con gran precisión en español, herramientas y razonamiento.",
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
    tag: "qwen2.5:14b",
    name: "Qwen 2.5 14B",
    category: "Conversación",
    description: "Gran precisión en redacción compleja, análisis y español avanzado.",
    sizeGb: 9.0,
    minRamGb: 16,
    recommendedVramGb: 12,
    tier: 3,
    params: "14B",
  },
  {
    tag: "phi4:14b",
    name: "Phi-4 14B",
    category: "Conversación",
    description: "Modelo insignia compacto de Microsoft con excelente desempeño general y técnico.",
    sizeGb: 9.1,
    minRamGb: 16,
    recommendedVramGb: 12,
    tier: 3,
    params: "14B",
  },
  {
    tag: "qwen3:14b",
    name: "Qwen 3 14B",
    category: "Conversación",
    description: "Salto notable en comprensión, escritura y agentes con herramientas locales.",
    sizeGb: 9.3,
    minRamGb: 16,
    recommendedVramGb: 12,
    tier: 3,
    params: "14B",
  },
  {
    tag: "gpt-oss:20b",
    name: "GPT-OSS 20B",
    category: "Conversación",
    description: "Modelo abierto de alto rendimiento general y razonamiento para equipos potentes.",
    sizeGb: 13.0,
    minRamGb: 24,
    recommendedVramGb: 16,
    tier: 4,
    params: "20B",
  },
  {
    tag: "mistral-small3.1:24b",
    name: "Mistral Small 3.1 24B",
    category: "Conversación",
    description: "Modelo multimodal rápido y potente de Mistral para equipos de 24-32 GB.",
    sizeGb: 15.0,
    minRamGb: 32,
    recommendedVramGb: 18,
    tier: 4,
    params: "24B",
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
    tag: "qwen3:30b",
    name: "Qwen 3 30B (MoE)",
    category: "Conversación",
    description: "Arquitectura MoE muy rápida para su tamaño (3B activos por token).",
    sizeGb: 19.0,
    minRamGb: 32,
    recommendedVramGb: 20,
    tier: 4,
    params: "30B",
  },
  {
    tag: "qwen2.5:32b",
    name: "Qwen 2.5 32B",
    category: "Conversación",
    description: "Gran profundidad analítica y fluidez en español para estaciones potentes.",
    sizeGb: 20.0,
    minRamGb: 32,
    recommendedVramGb: 24,
    tier: 4,
    params: "32B",
  },
  {
    tag: "qwen3:32b",
    name: "Qwen 3 32B",
    category: "Conversación",
    description: "Top de gama denso de Qwen 3 para equipos con 24+ GB VRAM o 32+ GB RAM.",
    sizeGb: 20.0,
    minRamGb: 32,
    recommendedVramGb: 24,
    tier: 4,
    params: "32B",
  },
  {
    tag: "llama3.1:70b",
    name: "Llama 3.1 70B",
    category: "Conversación",
    description: "Clásico de gran escala; requiere estación de trabajo con mucha memoria.",
    sizeGb: 43.0,
    minRamGb: 64,
    recommendedVramGb: 48,
    tier: 5,
    params: "70B",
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
  {
    tag: "llama4:scout",
    name: "Llama 4 Scout",
    category: "Conversación",
    description: "Arquitectura MoE multimodal de Meta con enorme ventana de contexto.",
    sizeGb: 67.0,
    minRamGb: 96,
    recommendedVramGb: 64,
    tier: 5,
    params: "109B",
  },
  {
    tag: "qwen3:235b",
    name: "Qwen 3 235B (MoE)",
    category: "Conversación",
    description: "Modelo frontera masivo de Qwen 3. Solo para servidores o estaciones multi-GPU.",
    sizeGb: 142.0,
    minRamGb: 160,
    recommendedVramGb: 128,
    tier: 5,
    params: "235B",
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
    tag: "qwen2.5-coder:3b",
    name: "Qwen 2.5 Coder 3B",
    category: "Programación",
    description: "Excelente equilibrio ligero para editar scripts, HTML/CSS y utilidades.",
    sizeGb: 1.9,
    minRamGb: 6,
    recommendedVramGb: 3,
    tier: 1,
    params: "3B",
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
    tag: "codestral:22b",
    name: "Codestral 22B",
    category: "Programación",
    description: "Especialista en código y relleno de contexto de Mistral AI.",
    sizeGb: 13.0,
    minRamGb: 24,
    recommendedVramGb: 16,
    tier: 4,
    params: "22B",
  },
  {
    tag: "devstral:24b",
    name: "Devstral 24B",
    category: "Programación",
    description: "Modelo agéntico de ingeniería de software para tareas sobre repositorios.",
    sizeGb: 14.0,
    minRamGb: 24,
    recommendedVramGb: 16,
    tier: 4,
    params: "24B",
  },
  {
    tag: "qwen3-coder:30b",
    name: "Qwen 3 Coder 30B",
    category: "Programación",
    description: "Generación avanzada de código y agentes de desarrollo con arquitectura MoE.",
    sizeGb: 19.0,
    minRamGb: 32,
    recommendedVramGb: 20,
    tier: 4,
    params: "30B",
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
    tag: "phi4-reasoning:14b",
    name: "Phi-4 Reasoning 14B",
    category: "Razonamiento",
    description: "Razonamiento técnico y matemático optimizado por Microsoft.",
    sizeGb: 11.0,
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
  {
    tag: "deepseek-r1:70b",
    name: "DeepSeek-R1 70B",
    category: "Razonamiento",
    description: "Máxima capacidad de razonamiento local. Requiere estación con 64+ GB RAM.",
    sizeGb: 43.0,
    minRamGb: 64,
    recommendedVramGb: 48,
    tier: 5,
    params: "70B",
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
    tag: "llava:7b",
    name: "LLaVA 7B",
    category: "Visión",
    description: "Análisis visual equilibrado para equipos de gama media.",
    sizeGb: 4.7,
    minRamGb: 12,
    recommendedVramGb: 6,
    tier: 2,
    params: "7B",
  },
  {
    tag: "minicpm-v:8b",
    name: "MiniCPM-V 8B",
    category: "Visión",
    description: "Gran lectura de texto en capturas y documentos con tamaño moderado.",
    sizeGb: 5.5,
    minRamGb: 12,
    recommendedVramGb: 8,
    tier: 2,
    params: "8B",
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
    tag: "qwen3-vl:8b",
    name: "Qwen 3 VL 8B",
    category: "Visión",
    description: "Nueva generación multimodal de Qwen para análisis visual y capturas de interfaz.",
    sizeGb: 6.1,
    minRamGb: 12,
    recommendedVramGb: 8,
    tier: 3,
    params: "8B",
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
