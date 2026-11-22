// Marque proposée (styleframe A3) : carré 2×2, deux cases pleines bleues, deux en contour.
import React from 'react';
import { C } from '../theme';

export const Mark: React.FC<{ size: number; fill?: number; color?: string }> = ({ size, fill = 1, color = C.accent }) => {
  const cell = (size - size * 0.1) / 2;
  const gap = size * 0.1;
  const b = Math.max(0.5, size * 0.055);
  const r = size * 0.11;
  const sq = (x: number, y: number, full: boolean) => (
    <div key={`${x}${y}`} style={{
      position: 'absolute', left: x * (cell + gap), top: y * (cell + gap), width: cell, height: cell, boxSizing: 'border-box',
      borderRadius: r, border: `${b}px solid ${color}`, background: full ? color : 'transparent', opacity: full ? fill : 1,
    }} />
  );
  return <div style={{ position: 'relative', width: size, height: size }}>{[sq(0, 0, true), sq(1, 0, false), sq(0, 1, false), sq(1, 1, true)]}</div>;
};
