// *******************************************************************************
// Copyright (c) 2026 Contributors to the Eclipse Foundation
//
// See the NOTICE file(s) distributed with this work for additional
// information regarding copyright ownership.
//
// This program and the accompanying materials are made available under the
// terms of the Apache License Version 2.0 which is available at
// https://www.apache.org/licenses/LICENSE-2.0
//
// SPDX-License-Identifier: Apache-2.0
// *******************************************************************************

#pragma once

namespace test
{
namespace impl
{

class Drawable
{
  public:
    /// \brief Draw the object.
    void draw() const;
};

class Serializable
{
  public:
    /// \brief Serialize the object.
    void serialize() const;
};

class Loggable
{
  public:
    /// \brief Log a message (private base - not public API).
    void log() const;
};

class Trackable
{
  public:
    /// \brief Track the object (protected base - not public API).
    void track() const;
};

class DirectBase
{
  public:
    explicit DirectBase(int);
    void inheritedPublic();
    virtual void overridden();
    void overloaded(int);
    void hiddenByPrivate();

  protected:
    void inheritedProtected();

  private:
    void privateBaseMember();
};

class DuplicateLeft
{
  public:
    void duplicate();
};

class DuplicateRight
{
  public:
    void duplicate();
};

// Multiple inheritance: two public bases contribute to the API surface,
// a private base and a protected base do NOT.
class Widget : public Drawable, public Serializable, private Loggable, protected Trackable
{
  public:
    /// \brief Construct a widget.
    Widget();

    /// \brief Update the widget.
    void update();
};

}  // namespace impl

/// \brief A directly exposed derived class.
/// \api
class Direct : public impl::DirectBase
{
  public:
    void own();
    void overridden() override;
    void overloaded(double);

  private:
    void hiddenByPrivate();
};

/// \brief A final class exposes no inherited protected members.
/// \api
class FinalDirect final : public impl::DirectBase
{
};

/// \brief Protected inheritance does not expose base members.
/// \api
class ProtectedDerived : protected impl::DirectBase
{
};

/// \brief Repeated inherited declarations are represented once.
/// \api
class MultipleDerived : public impl::DuplicateLeft, public impl::DuplicateRight
{
};

/// \brief Public using declarations promote selected base members.
/// \api
class PublicUsing : protected impl::DirectBase
{
  public:
    using impl::DirectBase::inheritedProtected;
    using impl::DirectBase::inheritedPublic;
    using impl::DirectBase::overloaded;
};

/// \brief Public using promotion remains public on final classes.
/// \api
class FinalPublicUsing final : protected impl::DirectBase
{
  public:
    using impl::DirectBase::inheritedProtected;
};

/// \brief Protected using declarations preserve protected access.
/// \api
class ProtectedUsing : public impl::DirectBase
{
  protected:
    using impl::DirectBase::inheritedPublic;
};

/// \brief Private using declarations do not expose base members.
/// \api
class PrivateUsing : public impl::DirectBase
{
  private:
    using impl::DirectBase::inheritedPublic;
};

/// \brief Public using declarations can expose members of non-public bases.
/// \api
class PrivateBaseUsing : private impl::DirectBase
{
  public:
    using impl::DirectBase::inheritedPublic;
};

/// \brief Inherited constructors remain tracked by their using declaration.
/// \api
class UsingConstructors : public impl::DirectBase
{
  public:
    using impl::DirectBase::DirectBase;
};

/// \brief A widget exposed via alias; inherits from multiple public bases.
/// \api
using Widget = impl::Widget;

}  // namespace test
