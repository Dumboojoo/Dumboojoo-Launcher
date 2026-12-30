/** Lets a normal mouse wheel move a row that scrolls sideways. */
export function sidewaysWheel(element: HTMLElement) {
  const onwheel = (event: WheelEvent) => {
    if (Math.abs(event.deltaY) <= Math.abs(event.deltaX)) return;
    const before = element.scrollLeft;
    element.scrollLeft += event.deltaY;
    if (element.scrollLeft !== before) event.preventDefault();
  };
  element.addEventListener("wheel", onwheel, { passive: false });
  return () => element.removeEventListener("wheel", onwheel);
}
