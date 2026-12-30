<script module lang="ts">
  const paths = {
    play: "M7 4.6v14.800a1 1 0 0 0 1.520.850l12-7.400a1 1 0 0 0 0-1.700l-12-7.400A1 1 0 0 0 7 4.600Z",
    plus: "M12 5v14M5 12h14",
    import: "M12 4v11M7.500 10.500 12 15l4.500-4.500M4.500 19.500h15",
    chevron: "M9 5l7 7-7 7",
    collection: "M4 9h16v10H4zM6.500 6h11M9 3h6",
    back: "M15 5l-7 7 7 7",
    close: "M6 6l12 12M18 6L6 18",
    minimize: "M5 12h14",
    maximize: "M6 6h12v12H6z",
    restore: "M8 8V5h11v11h-3M5 8h11v11H5z",
    search: "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14ZM16.200 16.200 20.500 20.500",
    star: "M12 3.800l2.500 5.200 5.700.800-4.100 4 1 5.700-5.100-2.700-5.100 2.700 1-5.700-4.100-4 5.700-.800z",
    settings:
      "M4 7h9M19 7h1M4 17h1M11 17h9M16 4.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5ZM8 14.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5Z",
    folder:
      "M4 6.500a1 1 0 0 1 1-1h4.500l2 2.500H19a1 1 0 0 1 1 1v8.500a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1z",
    edit: "M5 19l1-4L16 5l3 3L9 18zM14 7l3 3",
    trash: "M5 7h14M10 7V4.500h4V7M7 7l1 12.500h8L17 7",
    warning: "M12 4 2.800 19.500h18.400zM12 10v4.500M12 17v.100",
    trophy:
      "M7.500 4.500h9v5a4.500 4.500 0 0 1-9 0zM7.500 6H4.500a3.500 3.500 0 0 0 3.300 4.300M16.500 6h3a3.500 3.500 0 0 1-3.300 4.300M12 14v3.500M8.500 19.500h7M10 17.500h4",
    lock: "M6 10.500h12v9H6zM8.500 10.500V8a3.500 3.500 0 0 1 7 0v2.500",
    clock: "M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16ZM12 8v4.300l3 1.700",
    sparkle:
      "M11 4l1.700 4.800L17.500 10.500l-4.800 1.700L11 17l-1.700-4.800L4.500 10.500l4.800-1.700zM18.500 15.500v4M16.500 17.500h4",
    check: "M5 12.500l4.500 4.500L19 7.500",
    image: "M4 5h16v14H4zM4 16l5-5 4 4 2.500-2.500L20 17M15.500 9v.100",
  };
  export type IconName = keyof typeof paths;
</script>

<script lang="ts">
  let {
    name,
    size = 20,
    filled = false,
  }: { name: IconName; size?: number; filled?: boolean } = $props();
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill={filled || name === "play" ? "currentColor" : "none"}
  stroke="currentColor"
  stroke-width={name === "play" ? 0 : 1.7}
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  <path d={paths[name]} />
</svg>

<style>
  svg {
    flex-shrink: 0;
  }
</style>
