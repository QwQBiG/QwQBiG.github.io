---
title: 以太汽车
category: Coursework
summary: 大二的 Java 课程设计。把一张汽车销售表，做成能按品牌、地区和季度看的数据驾驶舱。
stack: [Java, Spring Boot, Vue, ECharts]
repo: QwQBiG/Definitely-not-a-crud
launch:
  label: Open dashboard
  href: https://cars.iqwqi.win/projects/java/car-sales-management-system/
weight: 30
---

## Definitely Not a CRUD

一开始只是想把增删改查写完。后来发现，「哪个品牌卖得最多」和「哪个品牌销售额最高」居然可以有两个答案。

试着切换上面的小看板，看看哪一季的排名变化最大。这里用的是仓库里的示例数据，进入完整系统需要登录。

## 一张表的旅行

Excel 里的记录先经过导入预览，确认后入库。Java 负责汇总销量、销售额和提成，Vue 把结果交给 ECharts 画出来。最后还能再导出一张 Excel。

兜了一圈，又回到了表格里。
