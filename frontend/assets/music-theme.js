let lastAccentCover;

function clampByte(n) {
  return Math.max(0, Math.min(255, Math.round(n)));
}

function normalizeAccentColor(r, g, b) {
  const lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255;
  if (lum < 0.24) {
    const t = (0.24 - lum) / Math.max(0.01, 1 - lum);
    return {
      r: clampByte(r + (245 - r) * t),
      g: clampByte(g + (245 - g) * t),
      b: clampByte(b + (247 - b) * t),
    };
  }
  if (lum > 0.56) {
    const scale = 0.56 / lum;
    return {
      r: clampByte(r * scale),
      g: clampByte(g * scale),
      b: clampByte(b * scale),
    };
  }
  return { r: clampByte(r), g: clampByte(g), b: clampByte(b) };
}

export function extractAccentColor(dataUrl) {
  if (!dataUrl) return Promise.resolve(null);
  return new Promise((resolve) => {
    const img = new Image();
    img.onerror = () => resolve(null);
    img.onload = () => {
      try {
        const size = 24;
        const c = document.createElement('canvas');
        c.width = size;
        c.height = size;
        const ctx = c.getContext('2d');
        ctx.drawImage(img, 0, 0, size, size);
        const px = ctx.getImageData(0, 0, size, size).data;

        let bestScore = -1;
        let br = 0;
        let bg = 0;
        let bb = 0;
        let sumR = 0;
        let sumG = 0;
        let sumB = 0;
        let sumW = 0;
        let midR = 0;
        let midG = 0;
        let midB = 0;
        let midCount = 0;

        for (let i = 0; i < px.length; i += 4) {
          const a = px[i + 3];
          if (a < 128) continue;
          const pr = px[i];
          const pg = px[i + 1];
          const pb = px[i + 2];
          const max = Math.max(pr, pg, pb);
          const min = Math.min(pr, pg, pb);
          const sat = max === 0 ? 0 : (max - min) / max;
          const lum = (0.299 * pr + 0.587 * pg + 0.114 * pb) / 255;

          if (lum > 0.1 && lum < 0.9) {
            midR += pr;
            midG += pg;
            midB += pb;
            midCount++;
          }

          if (lum <= 0.12 || lum >= 0.88) continue;
          const lumWeight = 1 - Math.abs(lum - 0.48) * 1.15;
          const score = Math.pow(sat, 1.35) * Math.max(0.1, lumWeight);
          if (score > bestScore) {
            bestScore = score;
            br = pr;
            bg = pg;
            bb = pb;
          }
          if (sat > 0.14) {
            const w = sat * sat * Math.max(0.15, lumWeight);
            sumR += pr * w;
            sumG += pg * w;
            sumB += pb * w;
            sumW += w;
          }
        }

        if (sumW > 0.3 && bestScore > 0.08) {
          const avgR = sumR / sumW;
          const avgG = sumG / sumW;
          const avgB = sumB / sumW;
          resolve(
            normalizeAccentColor(
              br * 0.65 + avgR * 0.35,
              bg * 0.65 + avgG * 0.35,
              bb * 0.65 + avgB * 0.35,
            ),
          );
          return;
        }
        if (bestScore > 0.08) {
          resolve(normalizeAccentColor(br, bg, bb));
          return;
        }
        if (midCount > 0) {
          resolve(normalizeAccentColor(midR / midCount, midG / midCount, midB / midCount));
          return;
        }
        resolve(null);
      } catch {
        resolve(null);
      }
    };
    img.src = dataUrl;
  });
}

export function deriveCoverTheme(color) {
  if (!color) {
    return {
      accent: '#0066cc',
      accentRgb: '0, 102, 204',
      accentSoft: 'rgba(0, 102, 204, 0.14)',
      accentBorder: 'rgba(0, 0, 0, 0.09)',
      accentMetal: '#d5e2f0',
      panelTint: 'rgba(245, 245, 247, 0.86)',
      barTintRgb: '245, 245, 247',
      barBorder: 'rgba(0, 0, 0, 0.08)',
      barShadow: 'rgba(0, 0, 0, 0.12)',
    };
  }
  const { r, g, b } = color;
  const accentRgb = `${r}, ${g}, ${b}`;
  const mix = (target, ratio) => clampByte(r * (1 - ratio) + target * ratio);
  return {
    accent: `rgb(${accentRgb})`,
    accentRgb,
    accentSoft: `rgba(${accentRgb}, 0.14)`,
    accentBorder: `rgba(${accentRgb}, 0.28)`,
    accentMetal: `rgb(${mix(242, 0.72)}, ${mix(244, 0.72)}, ${mix(248, 0.72)})`,
    panelTint: `rgba(${mix(245, 0.8)}, ${mix(245, 0.8)}, ${mix(247, 0.8)}, 0.86)`,
    barTintRgb: `${mix(245, 0.76)}, ${mix(246, 0.76)}, ${mix(249, 0.76)}`,
    barBorder: `rgba(${accentRgb}, 0.34)`,
    barShadow: `rgba(${accentRgb}, 0.22)`,
  };
}

export function applyAccentFromCover(dataUrl) {
  const cover = dataUrl || '';
  if (cover === lastAccentCover) return;
  lastAccentCover = cover;
  const root = document.documentElement.style;
  function applyTheme(theme) {
    root.setProperty('--af-accent', theme.accent);
    root.setProperty('--af-accent-rgb', theme.accentRgb);
    root.setProperty('--af-accent-soft', theme.accentSoft);
    root.setProperty('--af-accent-tint', theme.panelTint);
    root.setProperty('--af-accent-border', theme.accentBorder);
    root.setProperty('--af-accent-metal', theme.accentMetal);
  }
  if (!cover) return applyTheme(deriveCoverTheme(null));

  void extractAccentColor(cover).then((color) => {
    if (cover !== lastAccentCover) return;
    applyTheme(deriveCoverTheme(color));
  });
}

