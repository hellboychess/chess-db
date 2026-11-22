import React from 'react';
import { Composition } from 'remotion';
import { Main, MainProps } from './Main';
import { FPS, TOTAL } from './timeline';

export const Root: React.FC = () => (
  <>
    <Composition id="ChessDbPromo" component={Main} durationInFrames={TOTAL} fps={FPS} width={1920} height={1080}
      defaultProps={{ lang: 'fr', bgm: true } as MainProps} />
    <Composition id="ChessDbPromoTR" component={Main} durationInFrames={TOTAL} fps={FPS} width={1920} height={1080}
      defaultProps={{ lang: 'tr', bgm: true } as MainProps} />
  </>
);
