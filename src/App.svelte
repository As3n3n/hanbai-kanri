<script lang="ts">
  // 画面の切り替え（1画面で1つの作業）。起動時に更新を確認する
  import { onMount } from 'svelte'
  import { api, type UpdateInfo } from './lib/api'
  import Home from './screens/Home.svelte'
  import NotReady from './screens/NotReady.svelte'
  import UpdatePrompt from './screens/UpdatePrompt.svelte'
  import AdminLogin from './screens/admin/AdminLogin.svelte'
  import AdminMenu from './screens/admin/AdminMenu.svelte'
  import DeliveryWizard from './screens/delivery/DeliveryWizard.svelte'
  import InvoiceWizard from './screens/invoice/InvoiceWizard.svelte'
  import PaymentWizard from './screens/payment/PaymentWizard.svelte'
  import EstimateWizard from './screens/estimate/EstimateWizard.svelte'
  import SalesScreen from './screens/sales/SalesScreen.svelte'
  import SearchScreen from './screens/search/SearchScreen.svelte'
  import InsightsScreen from './screens/insights/InsightsScreen.svelte'

  const titles: Record<string, string> = {
    delivery: '納品書をつくる',
    invoice: '合計請求書をつくる',
    payment: '入金を記録する',
    estimate: '見積書をつくる',
    sales: '売上明細を見る',
    search: '前の伝票をさがす',
  }

  let screen = $state('home')
  let update = $state<UpdateInfo | null>(null)

  const home = () => (screen = 'home')

  onMount(async () => {
    try {
      update = await api.checkUpdate()
    } catch (e) {
      // ネットにつながっていないときなどは、だまって通常どおり使う
      console.warn(e)
    }
  })
</script>

{#if update}
  <UpdatePrompt info={update} onLater={() => (update = null)} />
{:else if screen === 'home'}
  <Home go={(s) => (screen = s)} />
{:else if screen === 'delivery'}
  <DeliveryWizard onHome={home} />
{:else if screen === 'invoice'}
  <InvoiceWizard onHome={home} />
{:else if screen === 'payment'}
  <PaymentWizard onHome={home} />
{:else if screen === 'estimate'}
  <EstimateWizard onHome={home} />
{:else if screen === 'sales'}
  <SalesScreen onHome={home} />
{:else if screen === 'search'}
  <SearchScreen onHome={home} />
{:else if screen === 'insights'}
  <InsightsScreen onHome={home} />
{:else if screen === 'admin'}
  <AdminLogin onBack={home} onUnlocked={() => (screen = 'admin-menu')} />
{:else if screen === 'admin-menu'}
  <AdminMenu onClose={home} onUpdateFound={(u) => (update = u)} />
{:else}
  <NotReady title={titles[screen] ?? ''} onBack={home} />
{/if}
