<script lang="ts">
  // 商品を選ぶ大きいボタン（番号・品名・単価）
  import type { Product } from '../../lib/api'
  import { yen } from '../../lib/format'

  let { product, onclick }: { product: Product; onclick: () => void } = $props()
</script>

<button class="btn item" {onclick}>
  <span class="code">{product.code}</span>
  <span class="name">{product.name}</span>
  <span class="price">
    {product.price ? `${yen(product.price)}円` : '単価なし'}{product.unit ? `／${product.unit}` : ''}
  </span>
</button>

<style>
  .item {
    justify-content: flex-start;
    gap: 24px;
    padding: 12px 28px;
    text-align: left;
    background: var(--card);
  }
  .code {
    min-width: 110px;
  }
  .name {
    flex: 1;
  }
  .price {
    font-size: 24px;
    font-weight: 400;
    white-space: nowrap;
  }
</style>
