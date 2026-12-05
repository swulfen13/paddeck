import { Widget } from '../layout';

/** Was jedes Widget bekommt: seine Daten und seine Größe in Pixeln. */
export type WidgetProps = {
  widget: Widget;
  width: number;
  height: number;
};
