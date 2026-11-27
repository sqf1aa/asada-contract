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

## 🛡️ Decisiones técnicas

| Decisión | Por qué |
|---|---|
| **Errores tipados** (`Result<_, Error>` con códigos agrupados 1xx–7xx) | El cliente recibe un error claro (`#203 MeterAlreadyRegistered`) en vez de un panic genérico. |
| **Módulos separados** (`contract`, `storage`, `tariff`, `types`, `events`, `errors`) | Cada archivo tiene una sola responsabilidad. `tariff.rs` es matemática pura y tiene sus propias pruebas unitarias. |
| **Almacenamiento acotado y paginado** | Las listas se guardan como entradas indexadas (`SubscriberAt(i)`, `BillPeriodAt(cuenta, i)`) y no como un `Vec` que crece sin límite. Las consultas se paginan (máximo 50 por página). |
| **TTL** | Las entradas se extienden al leerlas o escribirlas, para que los datos no expiren mientras se usen. |
| **Admin en dos pasos** (`propose_admin` → `accept_admin`) | Evita entregar el contrato a una dirección mal escrita. |
| **Pausa de emergencia** | Congela los movimientos de dinero si se detecta un problema. Las lecturas siguen funcionando. |
| **Contrato actualizable** (`upgrade`) | Permite corregir errores sin perder los datos ni cambiar la dirección. |
| **Aritmética verificada** (`checked_*` → `Error::Overflow`) | Ningún monto puede desbordarse en silencio. |
| **Checks → effects → interactions** | El estado se actualiza antes de transferir tokens. |
| **Snapshot de votantes** | Solo votan los abonados registrados antes de crear la propuesta, así nadie puede crear cuentas a mitad de la votación para inclinarla. |
| **Mora congelada en el recibo** | Si cambia la tarifa, los recibos ya emitidos mantienen sus condiciones. |
| **Medidores únicos** | Un medidor no puede estar en dos cuentas. Se libera al dar de baja al abonado, por ejemplo cuando se vende una casa. |
| **Pago en lote** (`pay_bills`, máximo 12) | Paga varios recibos con una sola transferencia. Es atómico: si uno falla, no se paga ninguno. |

---

## 🚀 Cómo correrlo

### Requisitos
- Rust + target `wasm32v1-none` (`rustup target add wasm32v1-none`)
- [Stellar CLI](https://developers.stellar.org/docs/tools/cli) (versión 28 o superior)

### Pruebas
```bash
cargo test
```

### Compilar
```bash
stellar contract build
# → target/wasm32v1-none/release/asada.wasm
```

### Desplegar en testnet
```bash
stellar keys generate admin --network testnet --fund
NATIVE=$(stellar contract id asset --asset native --network testnet)

stellar contract deploy \
  --wasm target/wasm32v1-none/release/asada.wasm \
  --source admin --network testnet --alias asada -- \
  --admin $(stellar keys address admin) \
  --token $NATIVE \
  --tariff '{"base_fee":"10000000","tier1_limit":15,"tier1_price":"500000","tier2_limit":40,"tier2_price":"1000000","tier3_price":"5000000","commercial_multiplier_bps":15000,"social_discount_bps":5000,"late_fee_bps":1000,"due_days":15,"emergency_limit":"1000000000","quorum_bps":3000}'
```
(Los montos están en stroops: 1 XLM = 10.000.000. Tarifa de ejemplo: cargo fijo de 1 XLM, 0,05 / 0,1 / 0,5 XLM por m³.)

### Probarlo en testnet
```bash
stellar keys generate neighbor --network testnet --fund
N=$(stellar keys address neighbor)
ADMIN=$(stellar keys address admin)

# Registrar abonado con lectura inicial de 100 m³
stellar contract invoke --id asada --source admin --network testnet -- \
  register_subscriber --account $N --meter_id MED-001 --category '"Residential"' --initial_reading 100

# Dos meses de lecturas: 10 m³ (1,5 XLM) y 25 m³ (2,75 XLM)
stellar contract invoke --id asada --source admin --network testnet -- \
  record_reading --reader $ADMIN --account $N --period 202610 --reading 110
stellar contract invoke --id asada --source admin --network testnet -- \
  record_reading --reader $ADMIN --account $N --period 202611 --reading 135

# El vecino paga los dos recibos de una sola vez
stellar contract invoke --id asada --source neighbor --network testnet -- \
  pay_bills --payer $N --account $N --periods '[202610,202611]'

# Reporta una fuga
stellar contract invoke --id asada --source neighbor --network testnet -- \
  report_incident --reporter $N --kind '"Leak"' --description "Leak on main street"

# Cualquiera puede ver las cuentas
stellar contract invoke --id asada --network testnet --source neighbor -- get_stats
```

---

## ✅ Pruebas

**59 pruebas**: 5 unitarias de la matemática de la tarifa y 54 de integración, separadas por módulo en [`contracts/asada/src/test/`](contracts/asada/src/test).

| Módulo | Qué se prueba |
|---|---|
| `tariff.rs` (unitarias) | Límites de cada bloque, overflow, mora antes y después del vencimiento, periodos válidos, validación de tarifa |
| `pricing.rs` | Cotización por bloques, comercial y social, tarifa inválida (también en el constructor), mora no retroactiva |
| `admin.rs` | Configuración inicial, **firma del admin verificada con `env.auths()`**, rechazo sin firma, admin en dos pasos, fontaneros, pausa |
| `subscribers.rs` | Registro, duplicados, medidores únicos, baja con deuda, reasignar un medidor, cambio de categoría, paginación y tope de página |
| `billing.rs` | Recibo por diferencia de lecturas, historial de periodos, lectura menor, periodo inválido, permisos, pago a tiempo y con mora, pago de un familiar, doble pago, pago en lote atómico, donaciones |
| `service.rs` | Suspensión con 2 recibos, reconexión al estar al día, cobro durante la suspensión, conteo de activos |
| `incidents.rs` | Ciclo completo, validaciones, solo abonados reportan, tope de emergencia, sin fondos no se registra el gasto |
| `governance.rs` | Aprobación y ejecución, rechazo por mayoría, empate, falta de quórum, reglas de voto, **snapshot de votantes**, cancelación, reversión si no hay fondos, propuestas inválidas |
| `integration.rs` | Un mes completo, y un año de operación con 5 abonados donde se verifica que **lo recaudado más lo donado menos lo gastado sea igual al saldo** |

```
test result: ok. 59 passed; 0 failed
```

### Prueba real en testnet
| Paso | Resultado |
|---|---|
| Despliegue | [tx b0af2cd6…](https://stellar.expert/explorer/testnet/tx/b0af2cd6e7be730282de3d22d622026f0d0a2b33d8124dc495e7e30ce1e7123f) |
| Lectura 100 → 110 m³ (202610) | Recibo de `15000000` stroops (1,5 XLM) |
| Lectura 110 → 135 m³ (202611) | Recibo de `27500000` stroops (2,75 XLM) |
| `pay_bills` de los dos meses | [tx 0f9db52a…](https://stellar.expert/explorer/testnet/tx/0f9db52a085b2ae624143458e3bf96efb8c8004bb5ffdffe1b030a44b4c1cb1f): `42500000` en una transferencia |
| Donación de 5 XLM | [tx 42581360…](https://stellar.expert/explorer/testnet/tx/42581360e32f68c98034f7c06d66ab631a1bce4968a9e17aca0b42900ce39713) |
| Reporte de fuga | Incidente #1 |
| Medidor duplicado | Rechazado con `Error(Contract, #203)` |
| `get_stats` | `bills_issued: 2, bills_paid: 2, total_collected: 42500000, total_donations: 50000000, total_consumption_m3: 35` |
| `treasury_balance` | `92500000` (9,25 XLM) |

---

## 📁 Estructura
```
.
├── Cargo.toml                    # workspace
└── contracts/asada
    ├── Cargo.toml
    └── src
        ├── lib.rs                # módulos y exports
        ├── contract.rs           # funciones públicas del contrato
        ├── storage.rs            # claves, TTL y accesores
        ├── tariff.rs             # matemática pura de la tarifa
        ├── types.rs              # structs y enums públicos
        ├── events.rs             # eventos
        ├── errors.rs             # códigos de error
        └── test/                 # pruebas de integración por módulo
```

## 🔮 Mejoras futuras
- Pagar en USDC o CRC tokenizado en vez de XLM.
- Frontend para que los vecinos vean las cuentas desde el celular.
- Lecturas automáticas con medidores IoT.
- Multifirma para la junta directiva (presidente + tesorero).
