const map =
  "<svg xmlns='http://www.w3.org/2000/svg' width='88' height='148'><defs><linearGradient id='r'><stop offset='0' stop-color='#f00'/><stop offset='1' stop-color='#000'/></linearGradient><linearGradient id='b' x2='0' y2='1'><stop offset='0' stop-color='#00f'/><stop offset='1' stop-color='#000'/></linearGradient><filter id='k'><feGaussianBlur stdDeviation='9'/></filter></defs><rect width='88' height='148' fill='#000'/><rect width='88' height='148' fill='url(#r)'/><rect width='88' height='148' fill='url(#b)' style='mix-blend-mode:screen'/><rect x='15' y='15' width='58' height='118' rx='29' fill='#800080' filter='url(#k)'/></svg>";

/** Bends what lies behind a floating control. Only Chromium applies SVG filters to a backdrop. */
export function Lens() {
  return (
    <svg aria-hidden width="0" height="0" style={{ position: "absolute" }}>
      <filter
        id="lens" x="0" y="0" width="100%" height="100%" filterUnits="objectBoundingBox"
        primitiveUnits="objectBoundingBox" colorInterpolationFilters="sRGB"
      >
        <feImage href={`data:image/svg+xml,${encodeURIComponent(map)}`} x="0" y="0" width="1" height="1" preserveAspectRatio="none" result="map" />
        <feDisplacementMap in="SourceGraphic" in2="map" scale="0.3" xChannelSelector="R" yChannelSelector="B" />
      </filter>
    </svg>
  );
}
