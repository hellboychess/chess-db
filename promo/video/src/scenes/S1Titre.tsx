// Plan 1 — Ouverture (blur-slide). Fenêtres de la démo (114 images) : titre 7→71, sous-titre 39→103.
import React from 'react';
import { AbsoluteFill } from 'remotion';
import { BlurLine } from '../lib/BlurLine';
import { useShotFrame } from '../lib/Shot';
import { C, FONT } from '../theme';
import type { Texts } from '../texts';

export const DarkStage: React.FC<{ glow?: [number, number]; children?: React.ReactNode }> = ({ glow = [50, 46], children }) => (
  <AbsoluteFill
    style={{
      background: `radial-gradient(ellipse 1000px 620px at ${glow[0]}% ${glow[1]}%, rgba(106,165,230,0.12), transparent 70%), linear-gradient(180deg, #131416, ${C.bgDeep})`,
    }}
  >
    {children}
  </AbsoluteFill>
);

export const S1Titre: React.FC<{ t: Texts }> = ({ t }) => {
  const f = useShotFrame();
  return (
    <DarkStage>
      <AbsoluteFill style={{ alignItems: 'center', justifyContent: 'center', flexDirection: 'column', gap: 28, fontFamily: FONT }}>
        <BlurLine text={t.s1Title} frame={f} start={7} fontSize={104} style={{ fontWeight: 700, color: C.text, letterSpacing: '-0.03em', lineHeight: 1.05, justifyContent: 'center' }} />
        <BlurLine text={t.s1Sub} frame={f} start={39} gap={0.04} dyRatio={0.6} fontSize={46} style={{ fontWeight: 450, color: C.text2, letterSpacing: '-0.01em', justifyContent: 'center' }} />
      </AbsoluteFill>
    </DarkStage>
  );
};
