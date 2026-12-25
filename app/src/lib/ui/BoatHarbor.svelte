<script lang="ts">
  // Decorative header artwork. Scope SVG references when more than one surface is mounted.
  const uid = $props.id();
</script>

<svg class="bt-coast" viewBox="0 0 330 104" aria-hidden="true" preserveAspectRatio="xMaxYMax meet">
 <defs>
 <linearGradient id="{uid}-fog"><stop stop-color="currentColor" stop-opacity="0"/><stop offset=".6" stop-color="currentColor" stop-opacity=".22"/><stop offset="1" stop-color="currentColor" stop-opacity=".36"/></linearGradient>
 <g id="{uid}-fir"><path fill="currentColor" d="M0 0l-4 10 2-1-4 7 3-1-5 8H8l-5-8 3 1-4-7 2 1z"/></g>
 </defs>
 <circle cx="210" cy="45" r="24" fill="color-mix(in srgb, var(--color-amber) 55%, var(--color-amberbg))" opacity=".8"/>
 <path fill="var(--color-pop)" opacity=".8" d="M146 32h66q-5-3-14-3-4-7-14-4-10-12-21 2-11-1-17 5M68 45h46q-5-4-12-4-8-9-17 0-12 0-17 4"/>
 <path fill="url(#{uid}-fog)" d="M0 74l42-5 18-6 21 1 38-20 16 9 18 4 12 4 34-14 18 7 18-4 16 5 28-16 51 4v39H0Z"/>
 <path fill="url(#{uid}-fog)" d="M0 76l64-7 37-12 29 10 23-4 21-3 24 7 29-9 54-5 49-21v48H0Z"/>
 <path fill="url(#{uid}-fog)" d="M0 74H330V104H0Z"/>
 <path fill="currentColor" opacity=".73" d="M215 75l16-5 11-6 8 1 4-6 19 1 12-7 14-2 17-7 14-3v34Z"/>
 <g opacity=".82"><use href="#{uid}-fir" transform="translate(283 37) scale(.8)"/><use href="#{uid}-fir" transform="translate(292 29)"/><use href="#{uid}-fir" transform="translate(301 33) scale(.8)"/><use href="#{uid}-fir" transform="translate(312 16) scale(1.4)"/><use href="#{uid}-fir" transform="translate(324 3) scale(1.9)"/></g>
 <path fill="var(--color-pop)" stroke="currentColor" stroke-width="1.5" d="M253 61l4-28h9l4 28zM257 26h9v7h-9z"/>
 <path fill="currentColor" d="M254 26l7.5-6 7.5 6zM254 32h15v3h-15zM256 41h11l1 7h-13zM260 55h3v6h-3z"/>
 <g stroke="currentColor" stroke-linecap="round" fill="none">
 <path d="M80 21q6-1 9 4 3-6 8-6M106 14q4-1 6 3 2-4 5-4M61 30q4 0 6 3 2-4 6-4" stroke-width="1.55"/>
 <path d="M17 81h36m6 0h24m8 11h32m-56 5h18m49-9h27m10 0h9m64-3h33m9-5h12m-26 15h47m-121-12h32M90 77h11m38 20h28m46-6h14" opacity=".45"/>
 <path d="M183 76h47m-38 4h36m-29 5h15m-19 5h22m-12 5h7" stroke="color-mix(in srgb, var(--color-amber) 55%, var(--color-amberbg))" stroke-width="2"/>
 </g>
 <g transform="translate(141 77) rotate(-7)">
 <path d="M-32-6h64L21 2h-42zM0-58h2v52H0z" fill="currentColor"/>
 <path d="M-3-53Q-15-25-30-12L-3-10Z" fill="currentColor"/>
 <path d="M5-54Q25-34 26-9L5-12Z" fill="var(--color-pop)" stroke="currentColor" stroke-width="1.4"/>
 <path d="M1-57l-15 4 15 3z" fill="color-mix(in srgb, var(--color-amber) 55%, var(--color-amberbg))"/>
 </g>
 <path d="M104 82h52m-37 3h15m31-4h12m54 15h21" stroke="currentColor" stroke-linecap="round" opacity=".75"/>
 </svg>
