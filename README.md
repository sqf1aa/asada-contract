# 💧 ASADA Transparente

Contrato inteligente en **Stellar (Soroban)** para que las ASADAS de Costa Rica cobren el agua y administren su fondo comunal de forma **transparente, automática y verificable**.

> **Desplegado en Testnet:** [`CDLEGYGPHNQKYVQ2PPKASX2KZZRFN5FQRGUTKYCNOAC2VRWRXX5S2KOS`](https://stellar.expert/explorer/testnet/contract/CDLEGYGPHNQKYVQ2PPKASX2KZZRFN5FQRGUTKYCNOAC2VRWRXX5S2KOS)

---

## 🧩 El problema

**En una frase:** en muchas comunidades rurales de Costa Rica, los vecinos pagan el agua pero no saben cuánto entró a la ASADA, en qué se gastó, ni por qué a unos les cortan el servicio y a otros no.

**El contexto:**
- En Costa Rica hay **más de 1.400 ASADAS** (Asociaciones Administradoras de Sistemas de Acueductos y Alcantarillados Comunales). Le llevan agua potable a cerca de **un tercio de la población**, sobre todo en zonas rurales.
- Las administra una **junta directiva de voluntarios**, y muchas veces llevan las cuentas en cuadernos o en hojas de Excel.
- Los problemas más comunes son:
  - 📒 **Cobros poco claros:** el vecino no sabe cómo se calculó su recibo.
  - 💸 **Fondos opacos:** no hay forma fácil de ver cuánto se recaudó y en qué se gastó.
  - 🤝 **Favoritismo:** a unos les cortan el servicio por mora y a otros no.
  - 🚰 **Reportes de fugas que se pierden:** nadie sabe si alguien los atendió.

**¿A quién afecta?** A doña María, que paga su recibo puntualmente y quiere saber si el dinero sirvió para arreglar la tubería rota frente a la escuela.

## 💡 La solución

Un contrato inteligente que actúa como el **libro de cuentas público** de la ASADA:

| Problema | Cómo lo resuelve el contrato |
|---|---|
| Cobros poco claros | La tarifa por bloques está **en el contrato**. Cualquiera puede simularla con `quote`. |
| Fondos opacos | Cada pago, donación y gasto queda en la blockchain. `get_stats` muestra lo facturado, lo recaudado, lo donado y lo gastado. |
| Gastos sin control | Los gastos grandes pasan por una **votación de los abonados** con quórum. |
| Emergencias | La junta puede gastar sin votación, pero **con un tope** y ligado a un incidente reportado. |
| Favoritismo en los cortes | Solo se puede suspender a quien tenga **2 o más recibos sin pagar**, y solo se reconecta cuando está al día. |
| Fugas ignoradas | Los reportes son públicos y tienen estado (`Open → InProgress → Resolved`) con nota de resolución. |

### ¿Por qué elegí este problema?
El agua es un servicio básico y las ASADAS dependen de la **confianza de la comunidad**. Cuando esa confianza se pierde, la gente deja de pagar y el acueducto se deteriora. Una blockchain pública como Stellar es ideal para esto: las transacciones son baratas, rápidas y **cualquier vecino puede verificar** las cuentas sin tener que confiar en nadie.

---

## ⚙️ Cómo funciona

### Roles
- **Junta directiva (admin):** registra abonados, fija la tarifa, propone gastos y atiende incidentes.
- **Fontaneros (readers):** registran las lecturas de los medidores.
- **Abonados (subscribers):** pagan recibos, reportan incidentes y votan los gastos.

### Tarifa escalonada (por bloques)
```
recibo = cargo_fijo
       + min(consumo, 15) × precio_bloque1
       + (consumo entre 15 y 40) × precio_bloque2
       + (consumo sobre 40) × precio_bloque3        ← castiga el desperdicio

Comercial: × 1.5      Tarifa social: −50%      Mora (después de 15 días): +10%
```

### Flujo de un mes
```
Fontanero ──record_reading──▶ Se genera el recibo (Bill) ──▶ deuda del abonado
Abonado   ──pay_bill(s)─────▶ Tokens al fondo de la ASADA (con mora si venció)
Junta     ──suspend_service─▶ Solo si debe 2+ recibos
Vecino    ──report_incident─▶ Junta: start_incident → emergency_expense → resolve_incident
Junta     ──create_proposal─▶ Abonados: vote ─▶ finalize_proposal ─▶ execute_proposal
```

### Funciones del contrato (48 exportadas)

| Área | Funciones |
|---|---|
| Admin | `__constructor`, `propose_admin`, `accept_admin`, `set_paused`, `upgrade`, `update_tariff`, `add_reader`, `remove_reader` |
| Abonados | `register_subscriber`, `update_category`, `deactivate_subscriber` |
| Facturación | `record_reading`, `pay_bill`, `pay_bills`, `donate`, `amount_due`, `quote` |
| Servicio | `suspend_service`, `reconnect_service` |
| Incidentes | `report_incident`, `start_incident`, `resolve_incident`, `emergency_expense` |
| Votación | `create_proposal`, `cancel_proposal`, `vote`, `finalize_proposal`, `execute_proposal` |
| Consultas | `get_stats`, `get_subscriber`, `subscriber_by_meter`, `list_subscribers`, `get_bill`, `list_bill_periods`, `get_incident`, `get_proposal`, `has_voted`, `treasury_balance`, ... |

Todas las acciones importantes emiten **eventos** (`BillIssued`, `BillPaid`, `ServiceSuspended`, `FundsSpent`, `VoteCast`, ...) que un frontend puede mostrar como historial público.

---

