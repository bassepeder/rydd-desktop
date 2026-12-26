import { addTaskHere } from "./ListView";
import { moveSelected, moveSelection, openSelected, trashSelected } from "./actions";
import { picker } from "./WhenPicker";
import { repeating } from "./RepeatPicker";
import { finder, setFinder } from "./Finder";
import { editing, items, selection, setEditing, setSelection, setView } from "./state";

function typing(e: KeyboardEvent) {
  const el = e.target as HTMLElement;
  return el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.isContentEditable;
}

export function onKeyDown(e: KeyboardEvent) {
  if (picker() || repeating() || finder() || typing(e)) return;
  const plain = !e.metaKey && !e.ctrlKey && !e.altKey;
  switch (e.key) {
    case "ArrowDown":
    case "ArrowUp": {
      e.preventDefault();
      const step = e.key === "ArrowDown" ? 1 : -1;
      if (e.metaKey) moveSelected(step);
      else moveSelection(step, e.shiftKey);
      break;
    }
    case "Enter":
      if (!plain) return;
      e.preventDefault();
      if (editing()) setEditing(null);
      else {
        const item = items().find((i) => i.uid === selection()[0]);
        if (item?.type === "project") setView({ kind: "project", uid: item.uid });
        else openSelected();
      }
      break;
    case " ":
      if (!plain) return;
      e.preventDefault();
      addTaskHere(selection().slice(-1)[0]);
      break;
    case "Escape":
      if (editing()) setEditing(null);
      else setSelection([]);
      break;
    case "Backspace":
    case "Delete":
      if (!plain) return;
      e.preventDefault();
      trashSelected();
      break;
    default:
      if (e.key.length === 1 && !e.metaKey && !e.ctrlKey && !e.altKey) {
        e.preventDefault();
        setFinder({ mode: "find", text: e.key });
      }
  }
}
