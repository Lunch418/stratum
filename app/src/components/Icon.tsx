// Значки интерфейса - один набор Lucide (ISC), линия в currentColor, чтобы
// жить в обеих темах. Имена здесь свои: по смыслу действия, а не по рисунку.
import {
  ArrowDownToLine, ArrowUp, ArrowUpToLine, Blend, Brush, Bug, ChartLine, Check, ChevronDown, ChevronRight, Circle, CircleX,
  Code, Command, Crop, Eraser, File, Folder, FolderKanban, FolderOpen, Grid3x3, Group, Hand, Image, Info, LineSquiggle, MessageSquare,
  Minus, Moon, MousePointer2, PaintBucket, Pause, Pencil, Pipette, Play, Plus, Printer, Redo2, RotateCcw, Save, Scissors, Search,
  Shapes, Slash, SplinePointer, SprayCan, Square, SquareMousePointer, SquareRoundCorner, SquareStack, StepBack, StepForward, Sun,
  Trash2, TriangleAlert, Type, Undo2, Ungroup, Waypoints, Workflow, X, AppWindow, Spline,
  type LucideIcon,
} from 'lucide-react';

const ICONS = {
  play: Play, pause: Pause, step: StepForward, back: StepBack, stop: Square, reset: RotateCcw,
  select: MousePointer2, pan: Hand, line: Slash, polyline: LineSquiggle, rect: Square, roundrect: SquareRoundCorner,
  ellipse: Circle, arc: Spline, text: Type, points: SplinePointer, group: Group, ungroup: Ungroup,
  up: ArrowUpToLine, down: ArrowDownToLine, parent: ArrowUp, trash: Trash2, undo: Undo2, redo: Redo2, sun: Sun, moon: Moon,
  file: File, folder: Folder, open: FolderOpen, project: FolderKanban, save: Save, print: Printer, info: Info, search: Search,
  close: X, check: Check, plus: Plus, minus: Minus, chevronRight: ChevronRight, chevronDown: ChevronDown,
  grid: Grid3x3, bitmap: Image, pencil: Pencil, eraser: Eraser, frect: SquareStack, fill: PaintBucket, spray: SprayCan,
  pick: Pipette, scissors: Scissors, crop: Crop, brush: Brush, blend: Blend, marquee: SquareMousePointer,
  scheme: Workflow, code: Code, window: AppWindow, picture: Image, icon: Shapes, graph: Waypoints,
  messages: MessageSquare, chart: ChartLine, debug: Bug, command: Command, warning: TriangleAlert, error: CircleX,
} satisfies Record<string, LucideIcon>;

const FILLED = new Set(['play', 'pause', 'step', 'back', 'stop']);

export type IconName = keyof typeof ICONS;

export function Icon({ name, size = 16, className }: { name: string; size?: number; className?: string }) {
  const Glyph = (ICONS as Record<string, LucideIcon>)[name];
  if (!Glyph) return null;
  return <Glyph className={className} size={size} strokeWidth={1.75} fill={FILLED.has(name) ? 'currentColor' : 'none'} aria-hidden="true" />;
}
