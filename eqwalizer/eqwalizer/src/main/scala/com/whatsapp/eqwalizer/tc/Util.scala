/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is dual-licensed under either the MIT license found in the
 * LICENSE-MIT file in the root directory of this source tree or the Apache
 * License, Version 2.0 found in the LICENSE-APACHE file in the root directory
 * of this source tree. You may select, at your option, one of the
 * above-listed licenses.
 */

package com.whatsapp.eqwalizer.tc

import com.whatsapp.eqwalizer.ast.Forms.*
import com.whatsapp.eqwalizer.ast.Types.*
import com.whatsapp.eqwalizer.ast.stub.Db
import com.whatsapp.eqwalizer.ast.{Id, RemoteId, Subst, Variance}

class Util(pipelineContext: PipelineContext) {
  private val module = pipelineContext.module
  private var recordCache: Map[(String, String), Option[RecDecl]] = Map.empty
  private var nativeRecordCache: Map[(String, String), Option[NativeRecDecl]] = Map.empty

  def globalFunId(module: String, id: Id): RemoteId = {
    val imports = Db.getImports(module).get
    val hostModule = imports.getOrElse(id, module)
    RemoteId(hostModule, id.name, id.arity)
  }

  def getFunType(module: String, id: Id): FunType =
    getFunType(globalFunId(module, id))

  def getRecord(module: String, name: String): RecDecl =
    getRecordOpt(module, name).getOrElse(
      sys.error(s"Cannot fetch record #$name{} from module $module. Current module: ${this.module}")
    )

  private def getRecordOpt(module: String, name: String): Option[RecDecl] =
    if (recordCache.contains((module, name))) {
      recordCache((module, name))
    } else {
      val recDecl = Db.getRecord(module, name)
      recordCache += ((module, name) -> recDecl)
      recDecl
    }

  def isRecordDefined(module: String, name: String, arity: Int): Boolean =
    getRecordOpt(module, name) match {
      case Some(recDecl) =>
        recDecl.fields.size == (arity - 1)
      case None =>
        false
    }

  def getNativeRecord(module: String, name: String): Option[NativeRecDecl] = {
    if (nativeRecordCache.contains((module, name))) {
      nativeRecordCache((module, name))
    } else {
      val decl = Db.getNativeRecord(module, name)
      nativeRecordCache += ((module, name) -> decl)
      decl
    }
  }

  def checkNativeRecordVisibility(id: RemoteId, decl: NativeRecDecl, pos: com.whatsapp.eqwalizer.ast.Pos): Unit = {
    if (id.module != module && !decl.exported) {
      pipelineContext.diagnosticsInfo.add(
        com.whatsapp.eqwalizer.tc.TcDiagnostics.NonExportedNativeRecord(pos, id.module, id.name)
      )
    }
  }

  def getRecordArity(module: String, name: String): Int = {
    getRecord(module, name).fields.size
  }

  def getFunType(fqn: RemoteId): FunType = {
    Db.getSpec(fqn.module, Id(fqn.name, fqn.arity)).map(_.ty) match {
      case Some(funType) =>
        funType
      case None =>
        val arity = fqn.arity
        FunType(0, List.fill(arity)(DynamicType), DynamicType)
    }
  }

  def getOverloadedSpec(fqn: RemoteId): Option[OverloadedFunSpec] =
    Db.getOverloadedSpec(fqn.module, Id(fqn.name, fqn.arity))

  def enterScope(env0: Env, scopeVars: Set[String]): Env = {
    var env = env0
    for {
      v <- scopeVars if !env0.contains(v)
    } env = env.updated(v, AnyType)
    env
  }

  def exitScope(env0: Env, env1: Env, scopeVars: Set[String]): Env = {
    val allVars = env0.keySet ++ scopeVars
    env1.view.filterKeys(allVars).toMap
  }

  private def typeDecl(id: RemoteId): Option[TypeDecl] =
    Db.getType(id.module, Id(id.name, id.arity))

  def isNominal(t: RemoteType): Boolean =
    typeDecl(t.id).exists(_.nominal)

  def isExternalOpaque(t: RemoteType): Boolean =
    t.id.module != module && typeDecl(t.id).exists(_.opaque)

  def hasIdentity(t: RemoteType): Boolean =
    isNominal(t) || isExternalOpaque(t)

  // Expose an opaque type's public arguments according to their variance.
  def opaqueBounds(left: RemoteType, right: RemoteType): List[(Type, Type)] =
    left.argTys.lazyZip(right.argTys).lazyZip(Variance.paramVariances(left.id)).flatMap {
      case (_, _, Variance.Constant)      => Nil
      case (l, r, Variance.Covariant)     => List(l -> r)
      case (l, r, Variance.Contravariant) => List(r -> l)
      case (l, r, Variance.Invariant)     => List(l -> r, r -> l)
    }

  // Transparent aliases on either side must unfold before a named type can lose its identity.
  def unfoldBeforeConnectives(t: RemoteType, other: Type): Boolean =
    !isExternalOpaque(t) && (!isNominal(t) || (other match {
      case _: UnionType | _: InterType => false
      case _                           => true
    }))

  def hasNamedHead(t: Type): Boolean = {
    def loop(current: Type, seen: Set[RemoteId]): Boolean = current match {
      case rt: RemoteType if !seen(rt.id) =>
        hasIdentity(rt) || loop(getTypeDeclBody(rt), seen + rt.id)
      case UnionType(types) => types.exists(loop(_, seen))
      case InterType(types) => types.exists(loop(_, seen))
      case _                => false
    }
    loop(t, Set.empty)
  }

  // An intersection's structural facet must not hide a named facet when
  // comparing type identities or pruning members of a union.
  def intersectionFacets(types: Set[Type], namedOnly: Boolean): Set[Type] =
    if (!namedOnly) types
    else {
      val named = types.filter(hasNamedHead)
      if (named.nonEmpty) named else types
    }

  def refineRemote(t: RemoteType, body: Type, refined: Type): Type =
    if (Subtype.isNoneType(refined)) NoneType
    else if (refined == body) t
    else if (isNominal(t)) t.copy(refinement = Some(refined))
    else refined

  // Distribute a nominal over its union body without turning the alternatives
  // into structural values that could match an unrelated nominal.
  def nominalUnionMembers(t: Type): Set[Type] = t match {
    case rt: RemoteType if isNominal(rt) =>
      def members(body: Type, seen: Set[RemoteId]): Set[Type] = body match {
        case UnionType(types) => types
        case ref: RemoteType if !seen(ref.id) =>
          val alternatives = members(getTypeDeclBody(ref), seen + ref.id)
          if (isNominal(ref)) alternatives.map(tp => ref.copy(refinement = Some(tp)))
          else alternatives
        case _ => Set.empty
      }
      members(rt, Set.empty)
    case _ => Set.empty
  }

  def hasNominalAncestor(t: RemoteType, ancestor: RemoteId): Boolean = {
    @scala.annotation.tailrec
    def loop(current: RemoteType, seen: Set[RemoteId]): Boolean =
      if (seen(current.id)) false
      else if (current.id == ancestor) true
      else
        getTypeDeclBody(current.copy(refinement = None)) match {
          case next: RemoteType => loop(next, seen + current.id)
          case _                => false
        }
    loop(t, Set.empty)
  }

  // Unfold transparent aliases before comparing named types. Callers handle
  // two references to the same external opaque through its argument bounds.
  def compareRemote[A](left: RemoteType, right: RemoteType, incompatible: A)(
      compare: (Type, Type) => A
  ): A =
    if (!hasIdentity(left)) compare(getTypeDeclBody(left), right)
    else if (!hasIdentity(right)) compare(left, getTypeDeclBody(right))
    else if (isNominal(left) && left.id == right.id) compare(getTypeDeclBody(left), getTypeDeclBody(right))
    else if (isNominal(left) && hasNominalAncestor(left, right.id)) compare(getTypeDeclBody(left), right)
    else if (isNominal(right) && hasNominalAncestor(right, left.id)) compare(left, getTypeDeclBody(right))
    else incompatible

  def getTypeDeclBody(t: RemoteType): Type =
    // Shape-based patterns can inspect an opaque value as term().
    if (isExternalOpaque(t)) AnyType
    else t.refinement.getOrElse(getTypeDeclBody(t.id, t.argTys))

  private def getTypeDeclBody(remoteId: RemoteId, args: List[Type]): Type = {
    remoteId match {
      case RemoteId("eqwalizer", "dynamic", 0) =>
        return DynamicType
      case RemoteId("eqwalizer", "dynamic", 1) =>
        return BoundedDynamicType(args.head)
      case RemoteId("eqwalizer", "inter", 2) =>
        return InterType(args.toSet)
      case _ =>
    }
    val id = Id(remoteId.name, remoteId.arity)
    def applyType(decl: TypeDecl): Type =
      if (id.arity == 0) decl.body
      else {
        val subst = decl.params.zip(args).map { case (FreeVarType(n), ty) => n -> ty }.toMap
        Subst.subst(subst, decl.body)
      }

    typeDecl(remoteId)
      .map(applyType)
      // A non-defined type should fail during stubs validation,
      // but we want to get the details in case if something goes wrong.
      .getOrElse(sys.error(s"module: $module, typeId: $remoteId"))
  }

  def flattenUnions(ty: Type): List[Type] = ty match {
    case UnionType(tys) =>
      tys.flatMap(flattenUnions).toList
    case rt: RemoteType if !hasIdentity(rt) =>
      val body = getTypeDeclBody(rt)
      body match {
        case UnionType(_) => flattenUnions(body)
        case _            => List(ty)
      }
    case _ => List(ty)
  }

  def isFunType(ty: Type, arity: Int): Boolean = ty match {
    case FunType(_, argTys, _) if argTys.size == arity => true
    case DynamicType                                   => true
    case NoneType                                      => true
    case AnyFunType                                    => true
    case AnyArityFunType(_)                            => true
    case rt: RemoteType =>
      val body = getTypeDeclBody(rt)
      isFunType(body, arity)
    case UnionType(tys) =>
      tys.forall(isFunType(_, arity))
    case InterType(tys) =>
      tys.exists(isFunType(_, arity))
    case BoundedDynamicType(_) => true
    case _                     => false
  }
}
