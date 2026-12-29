import type React from "react";
import { useRef } from "react";

const longPressMillis = 450;
const moveTolerance = 10;

export interface RowGestures {
    /** A plain click or tap. */
    onOpen: () => void;
    onToggle: () => void;
    onRange: () => void;
    /** Right click with a mouse. */
    onMenu: (position: { top: number; left: number }) => void;
}

/**
 * Click, Ctrl and Shift click, right click and long press on a row. While a
 * selection exists, a tap on a touch screen adds to it instead of opening.
 */
export const useRowGestures = (selecting: boolean) => {
    const timer = useRef<number>(undefined);
    const start = useRef({ x: 0, y: 0 });
    const touch = useRef(false);
    const longPressed = useRef(false);

    const cancel = () => window.clearTimeout(timer.current);

    return (gestures: RowGestures) => ({
        onPointerDown: (event: React.PointerEvent) => {
            touch.current = event.pointerType !== "mouse";
            longPressed.current = false;
            cancel();
            if (!touch.current) return;
            start.current = { x: event.clientX, y: event.clientY };
            timer.current = window.setTimeout(() => {
                longPressed.current = true;
                gestures.onToggle();
            }, longPressMillis);
        },
        onPointerMove: (event: React.PointerEvent) => {
            const { x, y } = start.current;
            if (
                Math.hypot(event.clientX - x, event.clientY - y) > moveTolerance
            ) {
                cancel();
            }
        },
        onPointerUp: cancel,
        onPointerCancel: cancel,
        onClick: (event: React.MouseEvent) => {
            if (longPressed.current) {
                longPressed.current = false;
            } else if (event.shiftKey) {
                gestures.onRange();
            } else if (event.ctrlKey || event.metaKey) {
                gestures.onToggle();
            } else if (touch.current && selecting) {
                gestures.onToggle();
            } else {
                gestures.onOpen();
            }
        },
        onContextMenu: (event: React.MouseEvent) => {
            event.preventDefault();
            if (!touch.current) {
                gestures.onMenu({ top: event.clientY, left: event.clientX });
            }
        },
    });
};
