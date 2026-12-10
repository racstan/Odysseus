<script lang="ts">
	// A thin Greek-key (meander) band along the bottom of a header (Settings, History), in bronze.
	// Inline SVG with a pattern: the app's CSP (default-src 'self') blocks data: images, so a CSS
	// mask or background image would not draw. Put it in a header with `position: relative`.
	const uid = $props.id();
</script>

<svg class="greek-key-band" aria-hidden="true" width="100%" height="6">
	<defs>
		<pattern id="{uid}-key" width="10" height="6" patternUnits="userSpaceOnUse">
			<path d="M0 5.5H10M8.5 5.5V0.5H2.5V3.5H5.5V2.5" fill="none" stroke="currentColor" stroke-width="1" />
		</pattern>
	</defs>
	<rect width="100%" height="6" fill="url(#{uid}-key)" />
</svg>

<style>
	.greek-key-band {
		position: absolute;
		left: 0;
		right: 0;
		bottom: -3px;
		display: block;
		color: rgb(196 146 74 / 0.7);
		pointer-events: none;
	}
</style>
