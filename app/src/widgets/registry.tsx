import { ComponentType } from 'react';

import { WidgetType } from '../layout';
import { AppFaderWidget, MicSelectWidget, MicWidget, MixerWidget, OutputWidget } from './audio';
import { DesktopsWidget, FocusWidget, KeyWidget, PowerWidget } from './controls';
import { LauncherWidget } from './launcher';
import { LyricsWidget } from './lyrics';
import { NowPlayingWidget } from './media';
import {
  AppButtonWidget,
  AppMuteWidget,
  AppSliderWidget,
  CpuMiniWidget,
  OutputToggleWidget,
  SoundTileWidget,
  VolumeStepWidget,
} from './single';
import { SoundboardWidget } from './soundboard';
import { SPECS, WIDGET_ORDER, WidgetSpec } from './specs';
import { PlaylistButtonWidget, PlaylistsWidget } from './spotify';
import { MonitorWidget, ProcessesWidget } from './system';
import { ClockWidget, TimerWidget } from './time';
import { VoiceWidget } from './voice';
import { WidgetProps } from './types';

const COMPONENTS: Record<WidgetType, ComponentType<WidgetProps>> = {
  key: KeyWidget,
  nowPlaying: NowPlayingWidget,
  lyrics: LyricsWidget,
  mixer: MixerWidget,
  appFader: AppFaderWidget,
  mic: MicWidget,
  micSelect: MicSelectWidget,
  output: OutputWidget,
  focus: FocusWidget,
  soundboard: SoundboardWidget,
  monitor: MonitorWidget,
  processes: ProcessesWidget,
  desktops: DesktopsWidget,
  launcher: LauncherWidget,
  power: PowerWidget,
  playlists: PlaylistsWidget,
  playlist: PlaylistButtonWidget,
  appSlider: AppSliderWidget,
  appMute: AppMuteWidget,
  volumeStep: VolumeStepWidget,
  appButton: AppButtonWidget,
  soundTile: SoundTileWidget,
  outputToggle: OutputToggleWidget,
  clock: ClockWidget,
  timer: TimerWidget,
  cpuMini: CpuMiniWidget,
  voice: VoiceWidget,
};

export const WIDGETS = Object.fromEntries(
  (Object.keys(SPECS) as WidgetType[]).map((t) => [t, { ...SPECS[t], Component: COMPONENTS[t] }]),
) as Record<WidgetType, WidgetSpec & { Component: ComponentType<WidgetProps> }>;

export { WIDGET_ORDER };
