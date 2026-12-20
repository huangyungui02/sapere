<script lang="ts">
  import { page } from "$app/state";
  import { Button } from "#lib/components/ui/button/index.js";
</script>
<div class="grid min-h-0 flex-1 place-content-center gap-4 p-6 text-center">
  <h1 class="text-lg font-semibold">无法打开页面</h1>
  <p class="text-sm text-muted-foreground">{page.error?.message}</p>
  <Button href="/" variant="outline">返回资料库</Button>
</div>
