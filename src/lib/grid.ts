/** Works out which rows are visible, so that only those exist in the page. */

export interface GridLayout {
  columns: number;
  itemWidth: number;
  rowHeight: number;
  totalHeight: number;
  /** Index of the first item to draw. */
  first: number;
  /** Index after the last item to draw. */
  end: number;
}

export interface GridOptions {
  count: number;
  width: number;
  viewportHeight: number;
  scrollTop: number;
  minItemWidth: number;
  gap: number;
  /** Height of an item for a given width, without the gap. */
  itemHeight: (width: number) => number;
  /** Rows drawn above and below the visible area. */
  overscan: number;
}

export function layoutGrid(options: GridOptions): GridLayout {
  const { count, width, viewportHeight, scrollTop, minItemWidth, gap, itemHeight, overscan } =
    options;
  const columns = Math.max(1, Math.floor((width + gap) / (minItemWidth + gap)));
  const itemWidth = Math.max(0, (width - gap * (columns - 1)) / columns);
  const rowHeight = itemHeight(itemWidth) + gap;
  const rows = Math.ceil(count / columns);
  const totalHeight = Math.max(0, rows * rowHeight - gap);

  // Filtering can shorten the list while it is scrolled down.
  const top = Math.min(Math.max(0, scrollTop), Math.max(0, totalHeight - viewportHeight));
  const firstRow = Math.max(0, Math.floor(top / rowHeight) - overscan);
  const endRow = Math.min(rows, Math.ceil((top + viewportHeight) / rowHeight) + overscan);
  return {
    columns,
    itemWidth,
    rowHeight,
    totalHeight,
    first: firstRow * columns,
    end: Math.min(count, endRow * columns),
  };
}
