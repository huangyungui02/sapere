<script lang="ts">
  import * as Dialog from "#lib/components/ui/dialog/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Input } from "#lib/components/ui/input/index.js";

  let {
    open = $bindable(false),
    busy,
    onSubmit,
  }: {
    open: boolean;
    busy: boolean;
    onSubmit: (url: string) => Promise<void>;
  } = $props();

  let podcastUrl = $state("");

  async function handleSubmit(event: SubmitEvent) {
    event.preventDefault();
    const url = podcastUrl.trim();
    if (!url || busy) return;
    open = false;
    podcastUrl = "";
    await onSubmit(url);
  }
</script>

<Dialog.Root bind:open>
  <Dialog.Content class="sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title>添加小宇宙播客</Dialog.Title>
      <Dialog.Description>
        粘贴公开单集链接，导入后可直接在线播放，需要时再点击转录生成逐字稿。
      </Dialog.Description>
    </Dialog.Header>

    <form onsubmit={handleSubmit} class="flex flex-col gap-4">
      <div class="flex flex-col gap-2">
        <label for="podcast-link" class="text-sm font-medium">单集链接</label>
        <Input
          id="podcast-link"
          type="url"
          placeholder="https://www.xiaoyuzhoufm.com/episode/…"
          bind:value={podcastUrl}
          disabled={busy}
          required
        />
      </div>

      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (open = false)}>取消</Button>
        <Button type="submit" disabled={busy || !podcastUrl.trim()}>添加到书库</Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>
